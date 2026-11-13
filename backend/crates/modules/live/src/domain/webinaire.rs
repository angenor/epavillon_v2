//! Les formes des routes de réunion des webinaires (12/11). Leur nom est celui
//! du type TypeScript de `frontend/app/types/admin-webinars.ts`.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// `PUT /admin/sessions/{id}/meeting/teams`. `teams_registration_url` n'est
/// pas au contrat du site : accepté pour coller le formulaire Microsoft d'une
/// séance en mode `external`, absent il garde le formulaire du cycle.
#[derive(Debug, Deserialize)]
pub struct TeamsMeetingPayload {
    pub teams_join_url: Option<String>,
    #[serde(default)]
    pub teams_registration_url: Option<String>,
}

/// La variante Teams de `WebinarSessionConnection`.
#[derive(Debug, Serialize)]
pub struct WebinarSessionConnection {
    pub provider: &'static str,
    pub teams_mode: String,
    pub teams_join_url: Option<String>,
    pub teams_registration_url: Option<String>,
    pub links_sent: i64,
    pub joined_page: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TeamsAttendanceRow {
    pub name: String,
    pub email: Option<String>,
    pub role: Option<String>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub first_join: Option<OffsetDateTime>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub last_leave: Option<OffsetDateTime>,
    pub duration_seconds: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct TeamsAttendanceImport {
    pub source: String,
    pub file_name: String,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub meeting_started_at: Option<OffsetDateTime>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub meeting_ended_at: Option<OffsetDateTime>,
    pub rows: Vec<TeamsAttendanceRow>,
}

/// `AttendanceImportResult` (= `AttendanceReportSummary`), gardé aussi dans
/// `live.meetings.provider_payload.attendance_report` pour l'écran de séance.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AttendanceReportSummary {
    #[serde(with = "time::serde::rfc3339")]
    pub imported_at: OffsetDateTime,
    pub imported_by: Option<String>,
    pub file_name: Option<String>,
    pub rows_read: i64,
    pub matched: i64,
    pub walk_ins: i64,
    pub ignored: i64,
}
