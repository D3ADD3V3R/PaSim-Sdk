//! Public, dependency-free Rust source contracts for PaSim backend adapters.
//!
//! This crate defines no binary ABI, wire transport, native loader or simulator.
//! The caller owns run state; the backend proposes a replacement without
//! mutating committed state (ENG-02).

use std::{error::Error, fmt, num::NonZeroU64};

/// Version of the Rust source-level backend contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContractVersion(pub u16);

/// The only supported backend contract version in this SDK release.
pub const CONTRACT_V1: ContractVersion = ContractVersion(1);

/// Absolute virtual time in unsigned nanoseconds since the run origin (TIME-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct VirtualTime(u64);

impl VirtualTime {
    /// The run origin.
    pub const ZERO: Self = Self(0);

    /// Constructs a timestamp from an exact nanosecond count.
    pub const fn from_nanos(nanoseconds: u64) -> Self {
        Self(nanoseconds)
    }

    /// Returns nanoseconds since the run origin.
    pub const fn as_nanos(self) -> u64 {
        self.0
    }
}

/// Backend identity and the capabilities implemented by this instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackendInfo {
    /// Stable namespaced backend identifier.
    pub id: &'static str,
    /// Backend implementation version, independent of the contract version.
    pub implementation_version: &'static str,
    /// Source contract implemented by this backend.
    pub contract_version: ContractVersion,
    /// Whether identical configuration and input sequences have repeatable outputs.
    pub deterministic: bool,
    /// Optional positive ceiling on the duration of a proposed step, in nanoseconds.
    pub max_step_ns: Option<NonZeroU64>,
}

/// Requirements the host applies before constructing run state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostRequirements {
    /// Exact contract version the host needs.
    pub contract_version: ContractVersion,
    /// Reject a backend that does not advertise deterministic execution.
    pub require_determinism: bool,
}

/// Failure to negotiate or honor a source-level execution contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContractError {
    /// The three contract versions (SDK, host and backend) do not all agree.
    IncompatibleVersion {
        /// Version actually implemented by this SDK.
        sdk: ContractVersion,
        /// Version requested by the host.
        host: ContractVersion,
        /// Version declared by the backend.
        backend: ContractVersion,
    },
    /// The host required deterministic execution but the backend does not advertise it.
    DeterminismUnavailable,
    /// The requested target is before committed virtual time.
    ReversedTime,
    /// A zero-duration step cannot make progress without an input.
    NoProgress,
    /// The proposed elapsed time is greater than the backend's advertised ceiling.
    StepTooLarge,
    /// A backend reported reaching a time different from the negotiated target.
    HorizonMismatch {
        /// Exact requested target.
        expected: VirtualTime,
        /// Actual reported time.
        reached: VirtualTime,
    },
}

impl fmt::Display for ContractError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompatibleVersion { sdk, host, backend } => write!(
                formatter,
                "incompatible contract versions: SDK {}, host {}, backend {}",
                sdk.0, host.0, backend.0
            ),
            Self::DeterminismUnavailable => {
                formatter.write_str("backend does not advertise determinism")
            }
            Self::ReversedTime => formatter.write_str("target precedes the committed time"),
            Self::NoProgress => formatter.write_str("a same-time step requires input"),
            Self::StepTooLarge => {
                formatter.write_str("requested duration exceeds the backend step ceiling")
            }
            Self::HorizonMismatch { expected, reached } => write!(
                formatter,
                "expected {} ns, backend reported {} ns",
                expected.as_nanos(),
                reached.as_nanos()
            ),
        }
    }
}

impl Error for ContractError {}

/// Step bounds from one successfully negotiated backend instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Agreement {
    max_step_ns: Option<NonZeroU64>,
}

/// Checks the exact contract version and capabilities before any run is opened.
///
/// # Errors
///
/// Rejects versions other than [CONTRACT_V1], host/backend disagreement, and
/// an unmet determinism requirement.
///
/// ```
/// use pasim_sdk::{BackendInfo, CONTRACT_V1, HostRequirements, VirtualTime, negotiate};
///
/// let info = BackendInfo {
///     id: "example.tally", implementation_version: "0.1.0",
///     contract_version: CONTRACT_V1, deterministic: true, max_step_ns: None,
/// };
/// let host = HostRequirements { contract_version: CONTRACT_V1, require_determinism: true };
/// let agreement = negotiate(info, host)?;
/// let request = agreement.request(VirtualTime::ZERO, VirtualTime::from_nanos(5), Some(&3_u32))?;
/// assert_eq!(request.elapsed_ns(), 5);
/// assert_eq!(request.input(), Some(&3));
/// # Ok::<(), pasim_sdk::ContractError>(())
/// ```
pub fn negotiate(info: BackendInfo, host: HostRequirements) -> Result<Agreement, ContractError> {
    if host.contract_version != CONTRACT_V1 || info.contract_version != CONTRACT_V1 {
        return Err(ContractError::IncompatibleVersion {
            sdk: CONTRACT_V1,
            host: host.contract_version,
            backend: info.contract_version,
        });
    }
    if host.require_determinism && !info.deterministic {
        return Err(ContractError::DeterminismUnavailable);
    }
    Ok(Agreement {
        max_step_ns: info.max_step_ns,
    })
}

impl Agreement {
    /// Constructs a bounded request, borrowing optional input at its target.
    ///
    /// # Errors
    ///
    /// Rejects backward time, a same-time request without input, or a request
    /// longer than the negotiated ceiling. The caller must choose a new target;
    /// the request is never silently shortened (TIME-01, TIME-02, ENG-01).
    pub fn request<'a, Input>(
        &self,
        from: VirtualTime,
        target: VirtualTime,
        input: Option<&'a Input>,
    ) -> Result<StepRequest<'a, Input>, ContractError> {
        let elapsed_ns = target
            .0
            .checked_sub(from.0)
            .ok_or(ContractError::ReversedTime)?;
        if elapsed_ns == 0 && input.is_none() {
            return Err(ContractError::NoProgress);
        }
        if self
            .max_step_ns
            .is_some_and(|ceiling| elapsed_ns > ceiling.get())
        {
            return Err(ContractError::StepTooLarge);
        }
        Ok(StepRequest {
            from,
            target,
            elapsed_ns,
            input,
        })
    }
}

/// Validated bounds and a borrowed input for one transition.
#[derive(Debug)]
pub struct StepRequest<'a, Input> {
    from: VirtualTime,
    target: VirtualTime,
    elapsed_ns: u64,
    input: Option<&'a Input>,
}

impl<'a, Input> StepRequest<'a, Input> {
    /// Timestamp of the committed state supplied by the host.
    pub const fn from(&self) -> VirtualTime {
        self.from
    }

    /// Exact timestamp the proposal must reach.
    pub const fn target(&self) -> VirtualTime {
        self.target
    }

    /// Elapsed virtual time in nanoseconds; zero only for same-time input.
    pub const fn elapsed_ns(&self) -> u64 {
        self.elapsed_ns
    }

    /// Input to deliver at the target after the elapsed interval.
    pub const fn input(&self) -> Option<&'a Input> {
        self.input
    }

    /// Checks the reported endpoint before a host publishes a proposal (ENG-01).
    ///
    /// # Errors
    ///
    /// Returns [ContractError::HorizonMismatch] if the times differ.
    pub fn verify_reached(&self, reached: VirtualTime) -> Result<(), ContractError> {
        if reached != self.target {
            return Err(ContractError::HorizonMismatch {
                expected: self.target,
                reached,
            });
        }
        Ok(())
    }
}

/// Owned candidate from a backend. The host checks the time before installing it.
#[derive(Debug)]
pub struct Proposal<State, Output> {
    /// Actual endpoint reached.
    pub reached: VirtualTime,
    /// Replacement run state, independent of committed data.
    pub state: State,
    /// Candidate observation for the target time.
    pub output: Output,
}

/// A synchronous, source-level backend contract, not a dynamic plugin ABI.
///
/// The host negotiates once per instance, owns one opened run state and calls
/// the backend only at committed boundaries. A backend must not mutate
/// committed state/configuration through aliases or publish external side effects
/// during proposals. Reset/shutdown drop run state; opening again creates fresh
/// state. There is no snapshot or rollback hook (ENG-02).
pub trait Backend {
    /// Backend-specific immutable run settings.
    type Configuration;
    /// Data supplied at one target time by the host.
    type Input;
    /// Owned data needed to continue the run.
    type State;
    /// Observation emitted after a successful commitment.
    type Output;
    /// Typed domain diagnostic specific to the backend.
    type Error: Error;

    /// Reports identity, version and supported capabilities for negotiation.
    fn info(&self) -> BackendInfo;

    /// Opens a run at [VirtualTime::ZERO] using an already negotiated contract.
    ///
    /// # Errors
    ///
    /// Reports invalid configuration or a backend initialization failure.
    fn open(&self, configuration: &Self::Configuration) -> Result<Self::State, Self::Error>;

    /// Borrows committed state and proposes an owned replacement at the target.
    ///
    /// # Errors
    ///
    /// Reports backend failure without changing the prior commitment.
    fn propose(
        &self,
        committed: &Self::State,
        request: &StepRequest<'_, Self::Input>,
    ) -> Result<Proposal<Self::State, Self::Output>, Self::Error>;
}
