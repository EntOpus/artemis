use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformEvent {
    pub event_id: Uuid,
    pub event_type: String,
    pub source: String,
    pub timestamp: DateTime<Utc>,
    pub subject_id: String,
    pub resource: EventResource,
    pub metadata: serde_json::Value,
    pub access: Option<EventAccess>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventResource {
    pub resource_type: String,
    pub resource_id: String,
    pub resource_name: Option<String>,
    pub resource_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventAccess {
    pub namespace: String,
    pub object: String,
    pub relation: String,
}

impl PlatformEvent {
    pub fn new(
        event_type: &str,
        subject_id: &str,
        resource: EventResource,
        metadata: serde_json::Value,
        access: Option<EventAccess>,
    ) -> Self {
        Self {
            event_id: Uuid::new_v4(),
            event_type: event_type.to_string(),
            source: "artemis".to_string(),
            timestamp: Utc::now(),
            subject_id: subject_id.to_string(),
            resource,
            metadata,
            access,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_resource() -> EventResource {
        EventResource {
            resource_type: "artifact".to_string(),
            resource_id: "abc-123".to_string(),
            resource_name: Some("firmware-v2.1.bin".to_string()),
            resource_url: None,
        }
    }

    #[test]
    fn test_platform_event_new() {
        let event = PlatformEvent::new(
            "artemis.artifact.uploaded",
            "user-1",
            sample_resource(),
            serde_json::json!({"key": "value"}),
            None,
        );
        assert_eq!(event.event_type, "artemis.artifact.uploaded");
        assert_eq!(event.source, "artemis");
        assert_eq!(event.subject_id, "user-1");
        assert!(!event.event_id.is_nil());
        assert!(event.access.is_none());
    }

    #[test]
    fn test_platform_event_with_access() {
        let access = EventAccess {
            namespace: "artifact".to_string(),
            object: "*".to_string(),
            relation: "manage".to_string(),
        };
        let event = PlatformEvent::new(
            "artemis.artifact.deleted",
            "user-1",
            sample_resource(),
            serde_json::json!({}),
            Some(access),
        );
        assert!(event.access.is_some());
        let a = event.access.unwrap();
        assert_eq!(a.namespace, "artifact");
        assert_eq!(a.relation, "manage");
    }

    #[test]
    fn test_unique_event_ids() {
        let e1 = PlatformEvent::new("t", "s", sample_resource(), serde_json::json!({}), None);
        let e2 = PlatformEvent::new("t", "s", sample_resource(), serde_json::json!({}), None);
        assert_ne!(e1.event_id, e2.event_id);
    }

    #[test]
    fn test_platform_event_serde_roundtrip() {
        let event = PlatformEvent::new(
            "artemis.artifact.uploaded",
            "user-42",
            EventResource {
                resource_type: "artifact".to_string(),
                resource_id: Uuid::new_v4().to_string(),
                resource_name: Some("firmware.bin".to_string()),
                resource_url: None,
            },
            serde_json::json!({"lifecycle": "stable", "size": 1024}),
            None,
        );
        let json = serde_json::to_string(&event).unwrap();
        let deserialized: PlatformEvent = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.event_id, event.event_id);
        assert_eq!(deserialized.event_type, event.event_type);
        assert_eq!(deserialized.source, "artemis");
        assert_eq!(deserialized.subject_id, event.subject_id);
    }

    #[test]
    fn test_event_resource_optional_fields() {
        let r = EventResource {
            resource_type: "artifact".to_string(),
            resource_id: "id".to_string(),
            resource_name: None,
            resource_url: None,
        };
        let json = serde_json::to_string(&r).unwrap();
        let deserialized: EventResource = serde_json::from_str(&json).unwrap();
        assert!(deserialized.resource_name.is_none());
        assert!(deserialized.resource_url.is_none());
    }
}
