CREATE TABLE oa_clients (
    customer_id text NOT NULL REFERENCES customers(id),
    id text NOT NULL REFERENCES customers(id),
    owner_id text NOT NULL REFERENCES users(id),
    basis text NOT NULL DEFAULT '',
    contact text NOT NULL DEFAULT '',
    PRIMARY KEY (customer_id, id)
);

CREATE TABLE oa_projects (
    customer_id text NOT NULL REFERENCES customers(id),
    id text NOT NULL,
    owner_id text NOT NULL REFERENCES users(id),
    name text NOT NULL,
    stage text NOT NULL,
    summary text NOT NULL DEFAULT '',
    risk text NOT NULL DEFAULT '',
    closed boolean NOT NULL DEFAULT false,
    progress jsonb NOT NULL DEFAULT '[]',
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, id)
);

ALTER TABLE approvals ADD CONSTRAINT approvals_project_fk FOREIGN KEY (customer_id, project_id) REFERENCES oa_projects(customer_id, id);

CREATE TABLE oa_project_clients (
    customer_id text NOT NULL,
    project_id text NOT NULL,
    client_id text NOT NULL,
    PRIMARY KEY (customer_id, project_id, client_id),
    FOREIGN KEY (customer_id, project_id) REFERENCES oa_projects(customer_id, id),
    FOREIGN KEY (customer_id, client_id) REFERENCES oa_clients(customer_id, id)
);

CREATE TABLE oa_followups (
    customer_id text NOT NULL,
    client_id text NOT NULL,
    id text NOT NULL,
    project_id text,
    actor_id text NOT NULL REFERENCES users(id),
    result text NOT NULL,
    next_step text NOT NULL,
    next_date date,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, id),
    FOREIGN KEY (customer_id, client_id) REFERENCES oa_clients(customer_id, id),
    FOREIGN KEY (customer_id, project_id, client_id) REFERENCES oa_project_clients(customer_id, project_id, client_id)
);

CREATE TABLE oa_contracts (
    customer_id text NOT NULL,
    id text NOT NULL,
    number text NOT NULL,
    name text NOT NULL,
    owner_id text NOT NULL REFERENCES users(id),
    client_id text NOT NULL,
    project_id text,
    approval_id text REFERENCES approvals(id),
    amount bigint NOT NULL CHECK (amount > 0),
    first_amount bigint CHECK (first_amount >= 0 AND first_amount <= amount),
    first_date date,
    basis text NOT NULL,
    next_step text NOT NULL DEFAULT '',
    risk text NOT NULL DEFAULT '',
    collection_check jsonb,
    history jsonb NOT NULL DEFAULT '[]',
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, id),
    FOREIGN KEY (customer_id, client_id) REFERENCES oa_clients(customer_id, id),
    FOREIGN KEY (customer_id, project_id, client_id) REFERENCES oa_project_clients(customer_id, project_id, client_id),
    UNIQUE (customer_id, number),
    UNIQUE (customer_id, approval_id),
    CHECK (approval_id IS NULL OR project_id IS NOT NULL)
);

CREATE TABLE oa_receipts (
    customer_id text NOT NULL,
    id text NOT NULL,
    contract_id text NOT NULL,
    actor_id text NOT NULL REFERENCES users(id),
    amount bigint NOT NULL CHECK (amount > 0),
    paid_date date NOT NULL,
    evidence text NOT NULL,
    verified_by text REFERENCES users(id),
    verified_at timestamptz,
    verification_evidence text,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, id),
    FOREIGN KEY (customer_id, contract_id) REFERENCES oa_contracts(customer_id, id)
);

CREATE TABLE oa_payment_confirmations (
    customer_id text NOT NULL REFERENCES customers(id),
    approval_id text NOT NULL REFERENCES approvals(id),
    amount bigint NOT NULL CHECK (amount > 0),
    paid_date date NOT NULL,
    reference text NOT NULL,
    receipt_ids text[] NOT NULL DEFAULT '{}',
    actor_id text NOT NULL REFERENCES users(id),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, approval_id),
    CHECK (length(btrim(reference)) > 0 OR cardinality(receipt_ids) > 0)
);

CREATE TABLE oa_seals (
    customer_id text NOT NULL REFERENCES customers(id),
    id text NOT NULL,
    owner_id text NOT NULL REFERENCES users(id),
    name text NOT NULL,
    credit_code text NOT NULL,
    license_id text NOT NULL REFERENCES attachments(id),
    image_id text NOT NULL REFERENCES attachments(id),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, id),
    CHECK (license_id <> image_id)
);

CREATE TABLE oa_file_cleanup (
    file_id text PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE oa_utilities (
    customer_id text NOT NULL REFERENCES customers(id),
    id text NOT NULL,
    kind text NOT NULL CHECK (kind IN ('schedules','contacts','knowledge','reports','invoices')),
    owner_id text NOT NULL REFERENCES users(id),
    data jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (customer_id, kind, id)
);

CREATE INDEX oa_receipts_contract ON oa_receipts(customer_id, contract_id);
CREATE INDEX oa_followups_client ON oa_followups(customer_id, client_id, created_at DESC);
CREATE INDEX oa_seals_owner ON oa_seals(customer_id, owner_id);
