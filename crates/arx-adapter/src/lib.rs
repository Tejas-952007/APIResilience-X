//! Safe adapter synthesis, `TransformOp` AST validation, restricted pure-data
//! interpreter, and regression validation engine for APIResilience-X (Phase 4).

pub mod interpreter;
pub mod regression;
pub mod synthesizer;
pub mod validator;

pub use interpreter::RestrictedTransformInterpreter;
pub use regression::RegressionEngine;
pub use synthesizer::AdapterSynthesizer;
pub use validator::{compute_ops_sha256, validate_adapter_spec, validate_json_pointer};

#[cfg(test)]
mod tests {
    use super::*;
    use arx_core::{
        AdapterId, AdapterSandbox, AdapterSpec, EndpointId, JsonPrimitive, SandboxLimits,
        SnapshotId, TransformOp, ValidationStatus,
    };
    use serde_json::json;

    fn sample_spec(ops: Vec<TransformOp>) -> AdapterSpec {
        let sha = compute_ops_sha256(&ops).expect("sha");
        AdapterSpec {
            adapter_id: AdapterId("adp-1".to_string()),
            endpoint_id: EndpointId("ep-1".to_string()),
            from_snapshot_id: SnapshotId("s1".to_string()),
            to_snapshot_id: SnapshotId("s2".to_string()),
            transform_ops: ops,
            rollback_safe: true,
            validation_status: ValidationStatus::Pending,
            artifact_sha256: sha,
            generated_at_ms: 1000,
        }
    }

    #[test]
    fn valid_rename_spec_passes_validation_and_interpreter_preserves_other_fields() {
        let spec = sample_spec(vec![TransformOp::RenameField {
            from_pointer: "/display_name".to_string(),
            to_pointer: "/name".to_string(),
        }]);
        assert!(validate_adapter_spec(&spec, SandboxLimits::default()).is_ok());

        let interp = RestrictedTransformInterpreter;
        let out = interp
            .apply(
                &spec,
                &json!({"id": "usr_1", "display_name": "Ada", "email": "ada@example.com"}),
                SandboxLimits::default(),
            )
            .expect("apply rename");
        assert_eq!(out["name"], "Ada");
        assert_eq!(out["id"], "usr_1");
        assert_eq!(out["email"], "ada@example.com");
        assert!(out.get("display_name").is_none());
    }

    #[test]
    fn unsafe_coercions_sensitive_defaults_and_bad_pointers_are_rejected() {
        let lossy = sample_spec(vec![TransformOp::CoerceChecked {
            pointer: "/tax_rate".to_string(),
            from_type: JsonPrimitive::Float,
            to_type: JsonPrimitive::Int,
        }]);
        assert!(validate_adapter_spec(&lossy, SandboxLimits::default()).is_err());

        let mask_err = sample_spec(vec![TransformOp::MapStatus { from: 503, to: 200 }]);
        assert!(validate_adapter_spec(&mask_err, SandboxLimits::default()).is_err());

        let bad_ptr = sample_spec(vec![TransformOp::RenameField {
            from_pointer: "/bad~2escape".to_string(),
            to_pointer: "/ok".to_string(),
        }]);
        assert!(validate_adapter_spec(&bad_ptr, SandboxLimits::default()).is_err());

        let sensitive_default = sample_spec(vec![TransformOp::InjectDefault {
            pointer: "/amount_cents".to_string(),
            default_value: json!(0),
        }]);
        assert!(validate_adapter_spec(&sensitive_default, SandboxLimits::default()).is_err());

        let cyclic = sample_spec(vec![
            TransformOp::RenameField {
                from_pointer: "/a".to_string(),
                to_pointer: "/b".to_string(),
            },
            TransformOp::RenameField {
                from_pointer: "/b".to_string(),
                to_pointer: "/a".to_string(),
            },
        ]);
        assert!(validate_adapter_spec(&cyclic, SandboxLimits::default()).is_err());
    }
}
