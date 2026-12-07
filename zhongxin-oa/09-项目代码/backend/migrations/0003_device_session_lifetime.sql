-- Native push bindings survive expiration and cleanup of the interactive session.
-- Logout and other explicit credential revocations delete or rebind them by hash.
ALTER TABLE devices DROP CONSTRAINT devices_session_hash_fkey;
CREATE INDEX devices_session_hash ON devices(session_hash);
CREATE INDEX devices_user ON devices(user_id);
