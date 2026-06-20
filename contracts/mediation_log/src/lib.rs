#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, Address, BytesN, Env, Symbol};

/// On-chain storage key namespace. A tagged enum is used so that session
/// records and the global counter can share a single key type without
/// collision.
#[derive(Clone)]
#[contracttype]
pub enum DataKey {
    /// A single mediation session record, keyed by the caller-chosen
    /// `session_id` (a monotonically increasing `u64`).
    Session(u64),
    /// Total number of sessions ever opened through this contract.
    SessionCount,
}

/// Full on-chain state of a mediation session. All fields are frozen as
/// soon as `closed` flips to `true` — the contract rejects any further
/// mutation of a closed session.
#[derive(Clone)]
#[contracttype]
pub struct SessionData {
    /// Address that opened the session and co-signed its creation.
    pub initiator: Address,
    /// Neutral mediator assigned to the dispute.
    pub mediator: Address,
    /// Counterparty address. Defaults to `initiator` until
    /// `join_session` is called; the `has_counterparty` flag is the
    /// source of truth for whether this field is meaningful.
    pub counterparty: Address,
    /// `false` until `join_session` is invoked.
    pub has_counterparty: bool,
    /// SHA-256 (or any 32-byte) hash of the off-chain dispute document.
    pub dispute_hash: BytesN<32>,
    /// Number of notes the mediator has appended to this session.
    pub note_count: u32,
    /// Hash of the most recent mediator note; previous hashes live
    /// off-chain and form the audit trail.
    pub latest_note_hash: BytesN<32>,
    /// Final outcome hash recorded by the mediator on closure.
    pub outcome_hash: BytesN<32>,
    /// `true` once the mediator has stamped the final outcome.
    pub outcome_set: bool,
    /// Whether the parties reached agreement.
    pub succeeded: bool,
    /// `true` once `close_session` has run; the record is immutable
    /// afterwards.
    pub closed: bool,
}

/// `MediationLog` is a Soroban smart contract that anchors out-of-court
/// mediation sessions on the Stellar blockchain. It is designed for
/// alternative-dispute-resolution (ADR) workflows: parties jointly
/// register a dispute with a neutral mediator, the mediator appends
/// hashed notes as the session progresses, and the final outcome
/// (agreement reached or not) is frozen on chain as a permanent
/// certificate of completion.
#[contract]
pub struct MediationLog;

#[contractimpl]
impl MediationLog {
    /// Open a new out-of-court mediation session. The initiating party
    /// and the designated mediator both co-sign the creation, anchoring
    /// `dispute_hash` (e.g. SHA-256 of the dispute description) on
    /// chain. The session starts in the "awaiting counterparty" state
    /// and the global session counter is incremented. Panics if a
    /// session with the same `session_id` already exists.
    pub fn open_session(
        env: Env,
        party: Address,
        mediator: Address,
        session_id: u64,
        dispute_hash: BytesN<32>,
    ) {
        // Both the initiating party and the mediator must authorize
        // the creation of a session record.
        party.require_auth();
        mediator.require_auth();

        let key = DataKey::Session(session_id);
        if env.storage().instance().has(&key) {
            panic!("session already exists");
        }

        let empty_hash = BytesN::from_array(&env, &[0u8; 32]);
        let session = SessionData {
            initiator: party.clone(),
            mediator: mediator.clone(),
            // Placeholder until join_session runs; the
            // `has_counterparty` flag is the source of truth.
            counterparty: party.clone(),
            has_counterparty: false,
            dispute_hash,
            note_count: 0,
            latest_note_hash: empty_hash.clone(),
            outcome_hash: empty_hash,
            outcome_set: false,
            succeeded: false,
            closed: false,
        };
        env.storage().instance().set(&key, &session);

        // Bump the global counter; the counter never decreases.
        let count: u32 = env
            .storage()
            .instance()
            .get::<DataKey, u32>(&DataKey::SessionCount)
            .unwrap_or(0u32);
        env.storage()
            .instance()
            .set(&DataKey::SessionCount, &(count + 1u32));

        env.events().publish(
            (Symbol::new(&env, "session_opened"), session_id),
            (party, mediator),
        );
    }

    /// Have the counterparty join an existing mediation session. The
    /// counterparty signs the join transaction; afterwards the session
    /// becomes "active" and the mediator may begin adding notes.
    /// Panics if the session is missing, a counterparty has already
    /// joined, or the session has been closed.
    pub fn join_session(env: Env, party: Address, session_id: u64) {
        party.require_auth();

        let key = DataKey::Session(session_id);
        let mut session: SessionData = env
            .storage()
            .instance()
            .get::<DataKey, SessionData>(&key)
            .expect("session not found");

        if session.closed {
            panic!("session closed");
        }
        if session.has_counterparty {
            panic!("counterparty already joined");
        }

        session.counterparty = party.clone();
        session.has_counterparty = true;
        env.storage().instance().set(&key, &session);

        env.events().publish(
            (Symbol::new(&env, "session_joined"), session_id),
            party,
        );
    }

    /// Append a mediator note to an active session. Only the assigned
    /// mediator may add notes; each successful call increments
    /// `note_count` and stores the latest `note_hash` on chain. Older
    /// notes live off-chain — the chain of hashes is the
    /// tamper-evident audit trail. Panics if the caller is not the
    /// assigned mediator, the session is missing, the counterparty has
    /// not joined, or the session has already been closed.
    pub fn add_note(env: Env, mediator: Address, session_id: u64, note_hash: BytesN<32>) {
        mediator.require_auth();

        let key = DataKey::Session(session_id);
        let mut session: SessionData = env
            .storage()
            .instance()
            .get::<DataKey, SessionData>(&key)
            .expect("session not found");

        if session.mediator != mediator {
            panic!("not the assigned mediator");
        }
        if session.closed {
            panic!("session closed");
        }
        if !session.has_counterparty {
            panic!("counterparty has not joined");
        }

        session.note_count = session.note_count.saturating_add(1);
        session.latest_note_hash = note_hash;
        env.storage().instance().set(&key, &session);

        env.events().publish(
            (Symbol::new(&env, "note_added"), session_id),
            session.note_count,
        );
    }

    /// Close an active mediation session. Only the assigned mediator
    /// may close; the final `outcome_hash` is stored on chain together
    /// with a boolean flag indicating whether the parties reached
    /// agreement. After closure the session becomes immutable and no
    /// further notes may be added. Panics on missing session, wrong
    /// caller, already-closed session, or a session that has not been
    /// joined yet.
    pub fn close_session(
        env: Env,
        mediator: Address,
        session_id: u64,
        outcome_hash: BytesN<32>,
        succeeded: bool,
    ) {
        mediator.require_auth();

        let key = DataKey::Session(session_id);
        let mut session: SessionData = env
            .storage()
            .instance()
            .get::<DataKey, SessionData>(&key)
            .expect("session not found");

        if session.mediator != mediator {
            panic!("not the assigned mediator");
        }
        if session.closed {
            panic!("session already closed");
        }
        if !session.has_counterparty {
            panic!("counterparty has not joined");
        }

        session.outcome_hash = outcome_hash;
        session.outcome_set = true;
        session.succeeded = succeeded;
        session.closed = true;
        env.storage().instance().set(&key, &session);

        env.events().publish(
            (Symbol::new(&env, "session_closed"), session_id),
            succeeded,
        );
    }

    /// Return a numeric completion status for the session, suitable for
    /// off-chain dashboards, court portals, and insurance claim
    /// systems to render a certificate of completion with a single
    /// read:
    ///
    /// * `0` — session id not found
    /// * `1` — opened, awaiting counterparty
    /// * `2` — active (counterparty joined, mediator has not closed)
    /// * `3` — closed with agreement
    /// * `4` — closed without agreement
    pub fn verify_completion(env: Env, session_id: u64) -> u32 {
        let key = DataKey::Session(session_id);
        let session_opt: Option<SessionData> =
            env.storage().instance().get::<DataKey, SessionData>(&key);
        let session = match session_opt {
            Some(s) => s,
            None => return 0,
        };
        if !session.closed {
            if !session.has_counterparty {
                return 1;
            }
            return 2;
        }
        if session.succeeded {
            3
        } else {
            4
        }
    }

    /// Return the mediator address assigned to a session. Useful for
    /// audit trails and for reputation systems that need to attribute
    /// closed sessions to a specific mediator. Panics if the session
    /// does not exist.
    pub fn get_mediator(env: Env, session_id: u64) -> Address {
        let key = DataKey::Session(session_id);
        let session: SessionData = env
            .storage()
            .instance()
            .get::<DataKey, SessionData>(&key)
            .expect("session not found");
        session.mediator
    }

    /// Return the total number of sessions ever opened through this
    /// contract. The counter is incremented on `open_session` and is
    /// never decremented — closed sessions stay on chain for audit
    /// purposes.
    pub fn session_count(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, u32>(&DataKey::SessionCount)
            .unwrap_or(0u32)
    }
}
