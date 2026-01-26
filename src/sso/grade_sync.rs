use crate::error::AppError;
use axum::http::StatusCode;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GradeScale {
    #[serde(rename = "french_20")]
    French20,
    #[serde(rename = "letter")]
    Letter,
    #[serde(rename = "ects")]
    ECTS,
    #[serde(rename = "percentage")]
    Percentage,
}

impl GradeScale {
    pub fn as_str(&self) -> &str {
        match self {
            GradeScale::French20 => "french_20",
            GradeScale::Letter => "letter",
            GradeScale::ECTS => "ects",
            GradeScale::Percentage => "percentage",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExportFormat {
    #[serde(rename = "JSON")]
    JSON,
    #[serde(rename = "CSV")]
    CSV,
    #[serde(rename = "XML")]
    XML,
}

impl ExportFormat {
    pub fn as_str(&self) -> &str {
        match self {
            ExportFormat::JSON => "JSON",
            ExportFormat::CSV => "CSV",
            ExportFormat::XML => "XML",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct GradeExport {
    pub exam_id: String,
    pub exam_title: String,
    pub export_date: String,
    pub scale: String,
    pub grades: Vec<StudentGrade>,
}

#[derive(Debug, Serialize)]
pub struct StudentGrade {
    pub student_id: String,
    pub student_username: String,
    pub score: String,
    pub max_score: String,
    pub percentage: f64,
    pub grade: String,
    pub completed_at: String,
}

/// Export grades for an exam in the specified format and scale
pub async fn export_grades(
    conn: &rusqlite::Connection,
    exam_id: &str,
    format: ExportFormat,
    scale: GradeScale,
) -> Result<String, AppError> {
    // Fetch exam details
    let exam_title: String = conn
        .query_row(
            "SELECT title FROM exams WHERE exam_id = ?1",
            params![exam_id],
            |row| row.get(0),
        )
        .map_err(|e| {
            AppError::new(
                StatusCode::NOT_FOUND,
                "exam_not_found",
                &format!("Exam not found: {}", e),
            )
        })?;

    // TODO: Fetch actual student grades from attempts table
    // This is a placeholder structure
    let grades = vec![];

    let export = GradeExport {
        exam_id: exam_id.to_string(),
        exam_title,
        export_date: chrono::Utc::now().to_rfc3339(),
        scale: scale.as_str().to_string(),
        grades,
    };

    match format {
        ExportFormat::JSON => export_to_json(&export),
        ExportFormat::CSV => export_to_csv(&export),
        ExportFormat::XML => export_to_xml(&export),
    }
}

fn export_to_json(export: &GradeExport) -> Result<String, AppError> {
    serde_json::to_string_pretty(export).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "export_error",
            &format!("Failed to serialize to JSON: {}", e),
        )
    })
}

fn export_to_csv(export: &GradeExport) -> Result<String, AppError> {
    let mut wtr = csv::Writer::from_writer(vec![]);

    // Write header
    wtr.write_record(&[
        "student_id",
        "student_username",
        "score",
        "max_score",
        "percentage",
        "grade",
        "completed_at",
    ])
    .map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "export_error",
            &format!("Failed to write CSV header: {}", e),
        )
    })?;

    // Write grades
    for grade in &export.grades {
        wtr.write_record(&[
            &grade.student_id,
            &grade.student_username,
            &grade.score,
            &grade.max_score,
            &format!("{:.2}", grade.percentage),
            &grade.grade,
            &grade.completed_at,
        ])
        .map_err(|e| {
            AppError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "export_error",
                &format!("Failed to write CSV record: {}", e),
            )
        })?;
    }

    let data = wtr.into_inner().map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "export_error",
            &format!("Failed to finalize CSV: {}", e),
        )
    })?;

    String::from_utf8(data).map_err(|e| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "export_error",
            &format!("Failed to convert CSV to string: {}", e),
        )
    })
}

fn export_to_xml(export: &GradeExport) -> Result<String, AppError> {
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<gradeExport>\n");
    xml.push_str(&format!(
        "  <examId>{}</examId>\n",
        escape_xml(&export.exam_id)
    ));
    xml.push_str(&format!(
        "  <examTitle>{}</examTitle>\n",
        escape_xml(&export.exam_title)
    ));
    xml.push_str(&format!(
        "  <exportDate>{}</exportDate>\n",
        escape_xml(&export.export_date)
    ));
    xml.push_str(&format!("  <scale>{}</scale>\n", escape_xml(&export.scale)));
    xml.push_str("  <grades>\n");

    for grade in &export.grades {
        xml.push_str("    <student>\n");
        xml.push_str(&format!(
            "      <id>{}</id>\n",
            escape_xml(&grade.student_id)
        ));
        xml.push_str(&format!(
            "      <username>{}</username>\n",
            escape_xml(&grade.student_username)
        ));
        xml.push_str(&format!(
            "      <score>{}</score>\n",
            escape_xml(&grade.score)
        ));
        xml.push_str(&format!(
            "      <maxScore>{}</maxScore>\n",
            escape_xml(&grade.max_score)
        ));
        xml.push_str(&format!(
            "      <percentage>{:.2}</percentage>\n",
            grade.percentage
        ));
        xml.push_str(&format!(
            "      <grade>{}</grade>\n",
            escape_xml(&grade.grade)
        ));
        xml.push_str(&format!(
            "      <completedAt>{}</completedAt>\n",
            escape_xml(&grade.completed_at)
        ));
        xml.push_str("    </student>\n");
    }

    xml.push_str("  </grades>\n");
    xml.push_str("</gradeExport>");

    Ok(xml)
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Convert a percentage score to different grading scales
pub fn convert_grade(percentage: f64, scale: &GradeScale) -> String {
    match scale {
        GradeScale::French20 => {
            format!("{:.1}/20", (percentage / 100.0) * 20.0)
        }
        GradeScale::Letter => {
            if percentage >= 93.0 {
                "A".to_string()
            } else if percentage >= 90.0 {
                "A-".to_string()
            } else if percentage >= 87.0 {
                "B+".to_string()
            } else if percentage >= 83.0 {
                "B".to_string()
            } else if percentage >= 80.0 {
                "B-".to_string()
            } else if percentage >= 77.0 {
                "C+".to_string()
            } else if percentage >= 73.0 {
                "C".to_string()
            } else if percentage >= 70.0 {
                "C-".to_string()
            } else if percentage >= 67.0 {
                "D+".to_string()
            } else if percentage >= 63.0 {
                "D".to_string()
            } else if percentage >= 60.0 {
                "D-".to_string()
            } else {
                "F".to_string()
            }
        }
        GradeScale::ECTS => {
            if percentage >= 90.0 {
                "A".to_string()
            } else if percentage >= 80.0 {
                "B".to_string()
            } else if percentage >= 70.0 {
                "C".to_string()
            } else if percentage >= 60.0 {
                "D".to_string()
            } else if percentage >= 50.0 {
                "E".to_string()
            } else {
                "F".to_string()
            }
        }
        GradeScale::Percentage => {
            format!("{:.1}%", percentage)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grade_conversion() {
        assert_eq!(convert_grade(95.0, &GradeScale::French20), "19.0/20");
        assert_eq!(convert_grade(95.0, &GradeScale::Letter), "A");
        assert_eq!(convert_grade(95.0, &GradeScale::ECTS), "A");
        assert_eq!(convert_grade(95.0, &GradeScale::Percentage), "95.0%");

        assert_eq!(convert_grade(75.0, &GradeScale::Letter), "C");
        assert_eq!(convert_grade(50.0, &GradeScale::ECTS), "E");
    }
}
