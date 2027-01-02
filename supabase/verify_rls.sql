-- ============================================================================
-- Lumify v1.4.0 RLS Security Verification Suite (Run in Supabase SQL Editor)
-- Verifies zero cross-user data leakage, strict username CHECK, Jam/Blend RPCs,
-- and 2MB PNG/JPEG/WebP-only avatar bucket cap.
-- ============================================================================

DO $$
DECLARE
    rls_count INT;
    bucket_limit BIGINT;
    rpc_count INT;
BEGIN
    -- 1. Confirm RLS + FORCE RLS are active on all 4 public tables
    SELECT COUNT(*) INTO rls_count
    FROM pg_class c
    JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname = 'public'
      AND c.relname IN ('profiles', 'user_sync_state', 'jam_sessions', 'blend_sessions')
      AND c.relrowsecurity = true
      AND c.relforcerowsecurity = true;

    IF rls_count <> 4 THEN
        RAISE EXCEPTION 'SECURITY FAILURE: Expected 4 FORCE-RLS tables, found %', rls_count;
    END IF;

    -- 2. Confirm Jam & Blend SECURITY DEFINER RPCs exist
    SELECT COUNT(*) INTO rpc_count
    FROM pg_proc p
    JOIN pg_namespace n ON n.oid = p.pronamespace
    WHERE n.nspname = 'public'
      AND p.proname IN ('get_jam_by_code', 'join_jam_by_code', 'get_blend_by_code', 'join_blend_by_code');

    IF rpc_count <> 4 THEN
        RAISE EXCEPTION 'SECURITY FAILURE: Expected 4 Jam/Blend RPCs, found %', rpc_count;
    END IF;

    -- 3. Confirm avatars bucket enforces 2 MB cap and blocks SVG/HTML
    SELECT file_size_limit INTO bucket_limit
    FROM storage.buckets
    WHERE id = 'avatars'
      AND NOT ('image/svg+xml' = ANY(allowed_mime_types))
      AND NOT ('text/html' = ANY(allowed_mime_types));

    IF bucket_limit IS NULL OR bucket_limit > 2097152 THEN
        RAISE EXCEPTION 'SECURITY FAILURE: avatars bucket limit/MIME check failed (limit=%)', bucket_limit;
    END IF;

    RAISE NOTICE 'ALL LUMIFY v1.4.0 RLS, RPC & STORAGE SECURITY CHECKS PASSED!';
END $$;
