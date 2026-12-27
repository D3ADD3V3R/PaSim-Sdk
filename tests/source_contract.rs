//! Downstream mock-host fixtures for the public v1 contract.

use pasim_sdk::{
    Backend, BackendInfo, CONTRACT_V1, ContractError, ContractVersion, HostRequirements, Proposal,
    StepRequest, VirtualTime, negotiate,
};
use std::{io, num::NonZeroU64};

struct PulseTally {
    report_offset: u64,
}

impl Backend for PulseTally {
    type Configuration = u32;
    type Input = u32;
    type State = u32;
    type Output = u32;
    type Error = io::Error;

    fn info(&self) -> BackendInfo {
        BackendInfo {
            id: "fixture.pulse_tally",
            implementation_version: "0.1.0",
            contract_version: CONTRACT_V1,
            deterministic: true,
            max_step_ns: NonZeroU64::new(4),
        }
    }

    fn open(&self, seed: &u32) -> Result<u32, io::Error> {
        Ok(*seed)
    }

    fn propose(
        &self,
        committed: &u32,
        request: &StepRequest<'_, u32>,
    ) -> Result<Proposal<u32, u32>, io::Error> {
        let next = committed
            .checked_add(request.input().copied().unwrap_or(0))
            .ok_or_else(|| io::Error::other("fixture tally overflow"))?;
        // A nonzero offset lets the test exercise an invalid backend endpoint.
        let reported_ns = request
            .target()
            .as_nanos()
            .checked_add(self.report_offset)
            .ok_or_else(|| io::Error::other("fixture timestamp overflow"))?;
        let reached = VirtualTime::from_nanos(reported_ns);
        Ok(Proposal {
            reached,
            state: next,
            output: next,
        })
    }
}

const REQUIREMENTS: HostRequirements = HostRequirements {
    contract_version: CONTRACT_V1,
    require_determinism: true,
};

#[test]
fn v1_rejects_future_versions_and_unmet_capabilities() {
    let info = PulseTally { report_offset: 0 }.info();
    for (backend, host) in [
        (ContractVersion(2), CONTRACT_V1),
        (CONTRACT_V1, ContractVersion(2)),
        (ContractVersion(2), ContractVersion(2)),
    ] {
        let info = BackendInfo {
            contract_version: backend,
            ..info
        };
        let requirements = HostRequirements {
            contract_version: host,
            ..REQUIREMENTS
        };
        assert_eq!(
            negotiate(info, requirements),
            Err(ContractError::IncompatibleVersion {
                sdk: CONTRACT_V1,
                host,
                backend
            })
        );
    }
    let info = BackendInfo {
        deterministic: false,
        ..info
    };
    assert_eq!(
        negotiate(info, REQUIREMENTS),
        Err(ContractError::DeterminismUnavailable)
    );
    assert!(
        negotiate(
            info,
            HostRequirements {
                require_determinism: false,
                ..REQUIREMENTS
            }
        )
        .is_ok()
    );
}

#[test]
fn time_01_time_02_and_eng_01_validate_the_requested_window() {
    let agreement = negotiate(PulseTally { report_offset: 0 }.info(), REQUIREMENTS).unwrap();
    let latest = VirtualTime::from_nanos(u64::MAX);
    let previous = VirtualTime::from_nanos(u64::MAX - 1);
    assert_eq!(
        agreement
            .request::<u32>(latest, previous, None)
            .unwrap_err(),
        ContractError::ReversedTime
    );
    assert_eq!(
        agreement.request::<u32>(latest, latest, None).unwrap_err(),
        ContractError::NoProgress
    );
    assert_eq!(
        agreement
            .request::<u32>(VirtualTime::ZERO, latest, None)
            .unwrap_err(),
        ContractError::StepTooLarge
    );
    let final_step = agreement.request::<u32>(previous, latest, None).unwrap();
    assert_eq!(final_step.from(), previous);
    assert_eq!(final_step.target(), latest);
    assert_eq!(final_step.elapsed_ns(), 1);
}

fn run_fixture() -> Vec<(u64, u32)> {
    let backend = PulseTally { report_offset: 0 };
    let agreement = negotiate(backend.info(), REQUIREMENTS).unwrap();
    let mut time = VirtualTime::ZERO;
    let mut state = backend.open(&2).unwrap();
    let mut trace = Vec::new();
    for (target, input) in [(2, Some(3)), (2, Some(5)), (4, None)] {
        let request = agreement
            .request(time, VirtualTime::from_nanos(target), input.as_ref())
            .unwrap();
        let candidate = backend.propose(&state, &request).unwrap();
        request.verify_reached(candidate.reached).unwrap();
        state = candidate.state;
        time = candidate.reached;
        trace.push((time.as_nanos(), candidate.output));
    }
    trace
}

#[test]
fn det_01_downstream_host_repeats_an_exact_committed_trace() {
    let expected = [(2, 5), (2, 10), (4, 10)];
    assert_eq!(run_fixture(), expected);
    assert_eq!(run_fixture(), expected);
}

#[test]
fn eng_02_bad_endpoints_and_backend_errors_leave_the_host_state_untouched() {
    let wrong = PulseTally { report_offset: 1 };
    let agreement = negotiate(wrong.info(), REQUIREMENTS).unwrap();
    let committed = wrong.open(&1).unwrap();
    let target = VirtualTime::from_nanos(2);
    let request = agreement
        .request(VirtualTime::ZERO, target, Some(&4))
        .unwrap();
    let candidate = wrong.propose(&committed, &request).unwrap();
    assert_eq!(
        request.verify_reached(candidate.reached),
        Err(ContractError::HorizonMismatch {
            expected: target,
            reached: VirtualTime::from_nanos(3)
        })
    );
    assert_eq!((committed, candidate.state), (1, 5));

    let committed = wrong.open(&u32::MAX).unwrap();
    assert!(wrong.propose(&committed, &request).is_err());
    assert_eq!(committed, u32::MAX);
}
