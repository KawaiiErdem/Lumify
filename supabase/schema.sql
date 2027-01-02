-- ============================================================================
-- Lumify v1.4.0 Hardened Supabase PostgreSQL Schema & Row-Level Security (RLS)
-- Zero-trust default-deny policies: every user can ONLY access their own data
-- or explicitly join an invite-code-gated Jam / Blend room.
-- ============================================================================

-- 1. Public-safe Profiles table (ONLY display info for Jam & Blend; NEVER stores email/secrets!)
CREATE TABLE IF NOT EXISTS public.profiles (
    id UUID PRIMARY KEY REFERENCES auth.users(id) ON DELETE CASCADE,
    username TEXT UNIQUE NOT NULL
        CONSTRAINT username_format CHECK (username ~ '^[a-z0-9_.]{3,24}$'),
    display_name TEXT NOT NULL DEFAULT ''
        CONSTRAINT display_name_len CHECK (char_length(display_name) <= 40),
    avatar_url TEXT
        CONSTRAINT avatar_url_len CHECK (avatar_url IS NULL OR char_length(avatar_url) <= 512),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE public.profiles ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.profiles FORCE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "profiles_select_authenticated" ON public.profiles;
CREATE POLICY "profiles_select_authenticated"
    ON public.profiles FOR SELECT
    TO authenticated
    USING (true);

DROP POLICY IF EXISTS "profiles_insert_own" ON public.profiles;
CREATE POLICY "profiles_insert_own"
    ON public.profiles FOR INSERT
    TO authenticated
    WITH CHECK (auth.uid() = id);

DROP POLICY IF EXISTS "profiles_update_own" ON public.profiles;
CREATE POLICY "profiles_update_own"
    ON public.profiles FOR UPDATE
    TO authenticated
    USING (auth.uid() = id)
    WITH CHECK (auth.uid() = id);

DROP POLICY IF EXISTS "profiles_delete_own" ON public.profiles;
CREATE POLICY "profiles_delete_own"
    ON public.profiles FOR DELETE
    TO authenticated
    USING (auth.uid() = id);

-- 2. Private Cross-Device Sync State (PC <-> Android: likes, playlists, theme, wrapped telemetry)
-- Strictly private: NO other user can ever read or write another user's sync payload!
CREATE TABLE IF NOT EXISTS public.user_sync_state (
    user_id UUID PRIMARY KEY REFERENCES auth.users(id) ON DELETE CASCADE,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb
        CONSTRAINT payload_size_limit CHECK (octet_length(payload::text) <= 524288),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE public.user_sync_state ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.user_sync_state FORCE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "sync_select_own" ON public.user_sync_state;
CREATE POLICY "sync_select_own"
    ON public.user_sync_state FOR SELECT
    TO authenticated
    USING (auth.uid() = user_id);

DROP POLICY IF EXISTS "sync_insert_own" ON public.user_sync_state;
CREATE POLICY "sync_insert_own"
    ON public.user_sync_state FOR INSERT
    TO authenticated
    WITH CHECK (auth.uid() = user_id);

DROP POLICY IF EXISTS "sync_update_own" ON public.user_sync_state;
CREATE POLICY "sync_update_own"
    ON public.user_sync_state FOR UPDATE
    TO authenticated
    USING (auth.uid() = user_id)
    WITH CHECK (auth.uid() = user_id);

DROP POLICY IF EXISTS "sync_delete_own" ON public.user_sync_state;
CREATE POLICY "sync_delete_own"
    ON public.user_sync_state FOR DELETE
    TO authenticated
    USING (auth.uid() = user_id);

-- 3. Live Jam Sessions (invite-code gated via SECURITY DEFINER RPC; zero table enumeration!)
CREATE TABLE IF NOT EXISTS public.jam_sessions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    host_id UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
    invite_code TEXT UNIQUE NOT NULL
        CONSTRAINT invite_code_fmt CHECK (invite_code ~ '^[A-Z0-9]{6,12}$'),
    current_track JSONB,
    position_ms BIGINT NOT NULL DEFAULT 0,
    is_playing BOOLEAN NOT NULL DEFAULT false,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE public.jam_sessions ADD COLUMN IF NOT EXISTS host_name TEXT NOT NULL DEFAULT '';
ALTER TABLE public.jam_sessions ADD COLUMN IF NOT EXISTS queue JSONB NOT NULL DEFAULT '[]'::jsonb;
ALTER TABLE public.jam_sessions ADD COLUMN IF NOT EXISTS participant_count INT NOT NULL DEFAULT 1;

ALTER TABLE public.jam_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.jam_sessions FORCE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "jam_host_all" ON public.jam_sessions;
CREATE POLICY "jam_host_all"
    ON public.jam_sessions FOR ALL
    TO authenticated
    USING (auth.uid() = host_id)
    WITH CHECK (auth.uid() = host_id);

CREATE OR REPLACE FUNCTION public.get_jam_by_code(p_code TEXT)
RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public
AS $$
DECLARE
    row_rec public.jam_sessions%ROWTYPE;
BEGIN
    IF auth.uid() IS NULL THEN
        RAISE EXCEPTION 'Authentication required';
    END IF;
    SELECT * INTO row_rec
    FROM public.jam_sessions
    WHERE invite_code = upper(trim(p_code))
    LIMIT 1;
    IF NOT FOUND THEN
        RETURN NULL;
    END IF;
    RETURN to_jsonb(row_rec);
END;
$$;

CREATE OR REPLACE FUNCTION public.join_jam_by_code(p_code TEXT)
RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public
AS $$
DECLARE
    row_rec public.jam_sessions%ROWTYPE;
BEGIN
    IF auth.uid() IS NULL THEN
        RAISE EXCEPTION 'Authentication required';
    END IF;
    UPDATE public.jam_sessions
    SET participant_count = LEAST(participant_count + 1, 50),
        updated_at = now()
    WHERE invite_code = upper(trim(p_code))
    RETURNING * INTO row_rec;
    IF NOT FOUND THEN
        RETURN NULL;
    END IF;
    RETURN to_jsonb(row_rec);
END;
$$;

REVOKE ALL ON FUNCTION public.get_jam_by_code(TEXT) FROM PUBLIC, anon;
GRANT EXECUTE ON FUNCTION public.get_jam_by_code(TEXT) TO authenticated;
REVOKE ALL ON FUNCTION public.join_jam_by_code(TEXT) FROM PUBLIC, anon;
GRANT EXECUTE ON FUNCTION public.join_jam_by_code(TEXT) TO authenticated;

-- 4. Blend Sessions (invite-code paired taste match & shared playlist; FORCE RLS + zero enumeration!)
CREATE TABLE IF NOT EXISTS public.blend_sessions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    invite_code TEXT UNIQUE NOT NULL
        CONSTRAINT blend_code_fmt CHECK (invite_code ~ '^[A-Z0-9]{6,12}$'),
    host_id UUID NOT NULL REFERENCES auth.users(id) ON DELETE CASCADE,
    host_name TEXT NOT NULL DEFAULT ''
        CONSTRAINT blend_host_name_len CHECK (char_length(host_name) <= 40),
    guest_id UUID REFERENCES auth.users(id) ON DELETE SET NULL,
    guest_name TEXT NOT NULL DEFAULT ''
        CONSTRAINT blend_guest_name_len CHECK (char_length(guest_name) <= 40),
    host_tracks JSONB NOT NULL DEFAULT '[]'::jsonb
        CONSTRAINT blend_host_tracks_cap CHECK (octet_length(host_tracks::text) <= 131072),
    guest_tracks JSONB NOT NULL DEFAULT '[]'::jsonb
        CONSTRAINT blend_guest_tracks_cap CHECK (octet_length(guest_tracks::text) <= 131072),
    blended_tracks JSONB NOT NULL DEFAULT '[]'::jsonb
        CONSTRAINT blend_merged_tracks_cap CHECK (octet_length(blended_tracks::text) <= 262144),
    taste_match_pct INT NOT NULL DEFAULT 0
        CONSTRAINT blend_match_range CHECK (taste_match_pct >= 0 AND taste_match_pct <= 100),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE public.blend_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.blend_sessions FORCE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "blend_member_select" ON public.blend_sessions;
CREATE POLICY "blend_member_select"
    ON public.blend_sessions FOR SELECT
    TO authenticated
    USING (auth.uid() = host_id OR auth.uid() = guest_id);

DROP POLICY IF EXISTS "blend_host_insert" ON public.blend_sessions;
CREATE POLICY "blend_host_insert"
    ON public.blend_sessions FOR INSERT
    TO authenticated
    WITH CHECK (auth.uid() = host_id);

DROP POLICY IF EXISTS "blend_member_update" ON public.blend_sessions;
CREATE POLICY "blend_member_update"
    ON public.blend_sessions FOR UPDATE
    TO authenticated
    USING (auth.uid() = host_id OR auth.uid() = guest_id)
    WITH CHECK (auth.uid() = host_id OR auth.uid() = guest_id);

DROP POLICY IF EXISTS "blend_host_delete" ON public.blend_sessions;
CREATE POLICY "blend_host_delete"
    ON public.blend_sessions FOR DELETE
    TO authenticated
    USING (auth.uid() = host_id);

CREATE OR REPLACE FUNCTION public.get_blend_by_code(p_code TEXT)
RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public
AS $$
DECLARE
    row_rec public.blend_sessions%ROWTYPE;
BEGIN
    IF auth.uid() IS NULL THEN
        RAISE EXCEPTION 'Authentication required';
    END IF;
    SELECT * INTO row_rec
    FROM public.blend_sessions
    WHERE invite_code = upper(trim(p_code))
    LIMIT 1;
    IF NOT FOUND THEN
        RETURN NULL;
    END IF;
    RETURN to_jsonb(row_rec);
END;
$$;

CREATE OR REPLACE FUNCTION public.join_blend_by_code(
    p_code TEXT,
    p_guest_name TEXT,
    p_guest_tracks JSONB,
    p_blended_tracks JSONB,
    p_match_pct INT
)
RETURNS JSONB
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = public
AS $$
DECLARE
    row_rec public.blend_sessions%ROWTYPE;
BEGIN
    IF auth.uid() IS NULL THEN
        RAISE EXCEPTION 'Authentication required';
    END IF;
    UPDATE public.blend_sessions
    SET guest_id = COALESCE(guest_id, auth.uid()),
        guest_name = left(coalesce(trim(p_guest_name), 'Misafir'), 40),
        guest_tracks = coalesce(p_guest_tracks, '[]'::jsonb),
        blended_tracks = coalesce(p_blended_tracks, '[]'::jsonb),
        taste_match_pct = GREATEST(0, LEAST(100, coalesce(p_match_pct, 75))),
        updated_at = now()
    WHERE invite_code = upper(trim(p_code))
      AND (guest_id IS NULL OR guest_id = auth.uid() OR host_id = auth.uid())
    RETURNING * INTO row_rec;
    IF NOT FOUND THEN
        RETURN NULL;
    END IF;
    RETURN to_jsonb(row_rec);
END;
$$;

REVOKE ALL ON FUNCTION public.get_blend_by_code(TEXT) FROM PUBLIC, anon;
GRANT EXECUTE ON FUNCTION public.get_blend_by_code(TEXT) TO authenticated;
REVOKE ALL ON FUNCTION public.join_blend_by_code(TEXT, TEXT, JSONB, JSONB, INT) FROM PUBLIC, anon;
GRANT EXECUTE ON FUNCTION public.join_blend_by_code(TEXT, TEXT, JSONB, JSONB, INT) TO authenticated;

-- 5. Avatar Storage Bucket: HARD 2 MB server-side cap + strictly PNG/JPEG/WebP (ZERO SVG/HTML XSS!)
INSERT INTO storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
VALUES (
    'avatars',
    'avatars',
    true,
    2097152,
    ARRAY['image/png', 'image/jpeg', 'image/webp']
)
ON CONFLICT (id) DO UPDATE
SET file_size_limit = 2097152,
    allowed_mime_types = ARRAY['image/png', 'image/jpeg', 'image/webp'];

DROP POLICY IF EXISTS "avatars_public_read" ON storage.objects;
CREATE POLICY "avatars_public_read"
    ON storage.objects FOR SELECT
    USING (bucket_id = 'avatars');

DROP POLICY IF EXISTS "avatars_owner_insert" ON storage.objects;
CREATE POLICY "avatars_owner_insert"
    ON storage.objects FOR INSERT
    TO authenticated
    WITH CHECK (
        bucket_id = 'avatars'
        AND (storage.foldername(name))[1] = auth.uid()::text
    );

DROP POLICY IF EXISTS "avatars_owner_update" ON storage.objects;
CREATE POLICY "avatars_owner_update"
    ON storage.objects FOR UPDATE
    TO authenticated
    USING (
        bucket_id = 'avatars'
        AND (storage.foldername(name))[1] = auth.uid()::text
    )
    WITH CHECK (
        bucket_id = 'avatars'
        AND (storage.foldername(name))[1] = auth.uid()::text
    );

DROP POLICY IF EXISTS "avatars_owner_delete" ON storage.objects;
CREATE POLICY "avatars_owner_delete"
    ON storage.objects FOR DELETE
    TO authenticated
    USING (
        bucket_id = 'avatars'
        AND (storage.foldername(name))[1] = auth.uid()::text
    );
