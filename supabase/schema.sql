-- ============================================================================
-- Lumify v1.3.0+ Hardened Supabase PostgreSQL Schema & Row-Level Security (RLS)
-- Zero-trust default-deny policies: every user can ONLY access their own data.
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

-- 2. Private Cross-Device Sync State (PC <-> Android: likes, playlists, theme, settings, offsets)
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

-- 3. Jam & Blend Room Foundations (invite-code gated, host-owned)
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

ALTER TABLE public.jam_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE public.jam_sessions FORCE ROW LEVEL SECURITY;

DROP POLICY IF EXISTS "jam_host_all" ON public.jam_sessions;
CREATE POLICY "jam_host_all"
    ON public.jam_sessions FOR ALL
    TO authenticated
    USING (auth.uid() = host_id)
    WITH CHECK (auth.uid() = host_id);

-- 4. Avatar Storage Bucket: HARD 2 MB server-side cap + strictly PNG/JPEG/WebP (ZERO SVG/HTML XSS!)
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
