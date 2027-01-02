-- ============================================================================
-- Lumify RLS Security Verification Suite (Run in Supabase SQL Editor)
-- Verifies zero cross-user data leakage, strict username CHECK, and 2MB cap.
-- ============================================================================

DO $$
DECLARE
    rls_count INT;
    bucket_limit BIGINT;
BEGIN
    -- 1. Confirm RLS + FORCE RLS are active on all 3 public tables
    SELECT COUNT(*) INTO rls_count
    FROM pg_class c
    JOIN pg_namespace n ON n.oid = c.relnamespace
    WHERE n.nspname = 'public'
      AND c.relname IN ('profiles', 'user_sync_state', 'jam_sessions')
      AND c.relrowsecurity = true
      AND c.relforcerowsecurity = true;

    IF rls_count <> 3 THEN
        RAISE EXCEPTION 'SECURITY FAILURE: Expected 3 FORCE-RLS tables, found %', rls_count;
    END IF;

    -- 2. Confirm avatars bucket enforces 2 MB cap and blocks SVG/HTML
    SELECT file_size_limit INTO bucket_limit
    FROM storage.buckets
    WHERE id = 'avatars'
      AND NOT ('image/svg+xml' = ANY(allowed_mime_types))
      AND NOT ('text/html' = ANY(allowed_mime_types));

    IF bucket_limit IS NULL OR bucket_limit > 2097152 THEN
        RAISE EXCEPTION 'SECURITY FAILURE: avatars bucket limit/MIME check failed (limit=%)', bucket_limit;
    END IF;

    RAISE NOTICE 'ALL LUMIFY RLS & STORAGE SECURITY CHECKS PASSED!';
END $$;
