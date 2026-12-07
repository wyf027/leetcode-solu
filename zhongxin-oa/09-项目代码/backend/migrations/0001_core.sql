CREATE TABLE customers (
    id text PRIMARY KEY,
    name text NOT NULL
);

CREATE TABLE users (
    id text PRIMARY KEY,
    customer_id text REFERENCES customers(id),
    username text NOT NULL,
    name text NOT NULL,
    phone text NOT NULL UNIQUE,
    password_hash text NOT NULL,
    role text NOT NULL CHECK (role IN ('hq_admin', 'customer_admin', 'employee')),
    active boolean NOT NULL DEFAULT true,
    seal_text text NOT NULL,
    must_change_password boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (customer_id, id),
    CHECK ((role = 'hq_admin') = (customer_id IS NULL))
);
CREATE UNIQUE INDEX users_username_key ON users(lower(username));

CREATE TABLE sessions (
    token_hash text PRIMARY KEY,
    user_id text NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    phone_verified boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL
);
CREATE INDEX sessions_user ON sessions(user_id);

CREATE TABLE otp_challenges (
    phone text PRIMARY KEY,
    code_hash text NOT NULL,
    issued_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    attempts integer NOT NULL DEFAULT 0,
    consumed boolean NOT NULL DEFAULT false
);

CREATE TABLE auth_throttles (
    key text PRIMARY KEY,
    since timestamptz NOT NULL,
    attempts integer NOT NULL
);

CREATE TABLE roles (
    customer_id text NOT NULL REFERENCES customers(id),
    id text NOT NULL,
    name text NOT NULL,
    permissions text[] NOT NULL,
    PRIMARY KEY (customer_id, id),
    UNIQUE (customer_id, name)
);

CREATE TABLE user_roles (
    customer_id text NOT NULL,
    user_id text NOT NULL,
    role_id text NOT NULL,
    PRIMARY KEY (customer_id, user_id, role_id),
    FOREIGN KEY (customer_id, user_id) REFERENCES users(customer_id, id) ON DELETE CASCADE,
    FOREIGN KEY (customer_id, role_id) REFERENCES roles(customer_id, id) ON DELETE CASCADE
);

CREATE TABLE admin_audit (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    customer_id text NOT NULL REFERENCES customers(id),
    actor_id text NOT NULL REFERENCES users(id),
    action text NOT NULL,
    subject_id text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE flows (
    customer_id text NOT NULL REFERENCES customers(id),
    id text NOT NULL,
    key text NOT NULL,
    name text NOT NULL,
    category text NOT NULL,
    description text NOT NULL DEFAULT '',
    enabled boolean NOT NULL DEFAULT false,
    public boolean NOT NULL DEFAULT false,
    version integer NOT NULL DEFAULT 0,
    preset boolean NOT NULL DEFAULT false,
    fields jsonb NOT NULL,
    nodes jsonb NOT NULL,
    PRIMARY KEY (customer_id, id)
);

CREATE TABLE flow_versions (
    customer_id text NOT NULL,
    flow_id text NOT NULL,
    version integer NOT NULL,
    definition jsonb NOT NULL,
    published_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, flow_id, version),
    FOREIGN KEY (customer_id, flow_id) REFERENCES flows(customer_id, id)
);

CREATE SEQUENCE approval_number;
CREATE TABLE approvals (
    id text PRIMARY KEY,
    customer_id text NOT NULL REFERENCES customers(id),
    flow_id text NOT NULL,
    version integer NOT NULL,
    flow_key text NOT NULL,
    flow_name text NOT NULL,
    number text NOT NULL UNIQUE,
    title text NOT NULL,
    applicant_id text NOT NULL REFERENCES users(id),
    applicant_name text NOT NULL,
    project_id text,
    status text NOT NULL CHECK (status IN ('pending', 'approved', 'rejected')),
    values_json jsonb NOT NULL,
    definition jsonb NOT NULL,
    round integer NOT NULL DEFAULT 1,
    request_id text,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (customer_id, id),
    UNIQUE (customer_id, applicant_id, request_id),
    FOREIGN KEY (customer_id, flow_id, version) REFERENCES flow_versions(customer_id, flow_id, version)
);
CREATE INDEX approvals_customer_project ON approvals(customer_id, project_id, created_at DESC);

CREATE TABLE approval_steps (
    approval_id text NOT NULL REFERENCES approvals(id) ON DELETE CASCADE,
    position integer NOT NULL,
    node_id text NOT NULL,
    label text NOT NULL,
    approver_id text NOT NULL REFERENCES users(id),
    approver_name text NOT NULL,
    status text NOT NULL CHECK (status IN ('waiting', 'pending', 'approved', 'rejected', 'skipped')),
    PRIMARY KEY (approval_id, position),
    UNIQUE (approval_id, node_id)
);
CREATE UNIQUE INDEX approval_steps_one_pending ON approval_steps(approval_id) WHERE status = 'pending';
CREATE INDEX approval_steps_approver ON approval_steps(approver_id, status, approval_id);

CREATE TABLE approval_history (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    approval_id text NOT NULL REFERENCES approvals(id) ON DELETE CASCADE,
    position integer,
    action text NOT NULL CHECK (action IN ('submit', 'approve', 'reject')),
    actor_id text NOT NULL REFERENCES users(id),
    actor_name text NOT NULL,
    comment text NOT NULL DEFAULT '',
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (approval_id, position),
    FOREIGN KEY (approval_id, position) REFERENCES approval_steps(approval_id, position)
);

CREATE TABLE approval_cc (
    approval_id text NOT NULL REFERENCES approvals(id) ON DELETE CASCADE,
    user_id text NOT NULL REFERENCES users(id),
    PRIMARY KEY (approval_id, user_id)
);

CREATE TABLE attachments (
    id text PRIMARY KEY,
    customer_id text NOT NULL REFERENCES customers(id),
    owner_id text NOT NULL REFERENCES users(id),
    name text NOT NULL,
    content_type text NOT NULL,
    size bigint NOT NULL CHECK (size > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (customer_id, id)
);

CREATE TABLE approval_attachments (
    customer_id text NOT NULL,
    approval_id text NOT NULL,
    attachment_id text NOT NULL,
    PRIMARY KEY (approval_id, attachment_id),
    FOREIGN KEY (customer_id, approval_id) REFERENCES approvals(customer_id, id) ON DELETE CASCADE,
    FOREIGN KEY (customer_id, attachment_id) REFERENCES attachments(customer_id, id)
);

CREATE TABLE devices (
    token text PRIMARY KEY,
    user_id text NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    session_hash text NOT NULL REFERENCES sessions(token_hash) ON DELETE CASCADE,
    platform text NOT NULL CHECK (platform IN ('ios', 'android', 'web')),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE notifications (
    id text PRIMARY KEY,
    customer_id text NOT NULL REFERENCES customers(id),
    user_id text NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    approval_id text,
    position integer,
    title text NOT NULL,
    body text NOT NULL,
    is_read boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (customer_id, approval_id) REFERENCES approvals(customer_id,id) ON DELETE CASCADE,
    FOREIGN KEY (approval_id, position) REFERENCES approval_steps(approval_id, position)
);
CREATE INDEX notifications_inbox ON notifications(customer_id, user_id, created_at DESC);

CREATE TABLE push_outbox (
    notification_id text NOT NULL REFERENCES notifications(id) ON DELETE CASCADE,
    device_token text NOT NULL,
    attempts integer NOT NULL DEFAULT 0,
    next_at timestamptz NOT NULL DEFAULT now(),
    delivered_at timestamptz,
    PRIMARY KEY (notification_id, device_token)
);
CREATE INDEX push_outbox_due ON push_outbox(next_at) WHERE delivered_at IS NULL;
