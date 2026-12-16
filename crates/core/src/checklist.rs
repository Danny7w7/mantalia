//! Formularios de checklist: preguntas, respuestas y cambios entre inspecciones.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    /// Respuesta corta
    Text,
    /// Párrafo
    Textarea,
    /// Casillas: varias opciones a la vez
    Checkbox,
    /// Opción única (sí/no, apto/no apto…)
    Radio,
    /// Lista desplegable
    Select,
}

impl FieldKind {
    pub const ALL: [FieldKind; 5] = [Self::Radio, Self::Checkbox, Self::Select, Self::Text, Self::Textarea];
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Textarea => "textarea",
            Self::Checkbox => "checkbox",
            Self::Radio => "radio",
            Self::Select => "select",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Respuesta corta",
            Self::Textarea => "Párrafo",
            Self::Checkbox => "Casillas de verificación",
            Self::Radio => "Opción única",
            Self::Select => "Lista desplegable",
        }
    }
    pub fn has_options(self) -> bool {
        matches!(self, Self::Checkbox | Self::Radio | Self::Select)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub label: String,
    pub kind: FieldKind,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
}

/// Respuestas: id de pregunta → valores (uno para texto/opción única, varios para casillas).
pub type Answers = BTreeMap<String, Vec<String>>;

/// Devuelve los textos de las preguntas obligatorias sin responder.
pub fn missing_required(questions: &[Question], answers: &Answers) -> Vec<String> {
    questions
        .iter()
        .filter(|q| q.required)
        .filter(|q| answers.get(&q.id).map(|v| v.iter().all(|s| s.trim().is_empty())).unwrap_or(true))
        .map(|q| q.label.clone())
        .collect()
}

/// Solo lo que se respondió, sin espacios sobrantes ni preguntas que no están.
pub fn clean(questions: &[Question], answers: &Answers) -> Answers {
    questions
        .iter()
        .filter_map(|q| {
            let values: Vec<String> =
                answers.get(&q.id)?.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            (!values.is_empty()).then(|| (q.id.clone(), values))
        })
        .collect()
}

/// Si las respuestas son de estas preguntas. No lo son cuando el formulario cambió
/// mientras alguien lo llenaba.
pub fn fits(questions: &[Question], answers: &Answers) -> bool {
    answers.iter().all(|(id, values)| {
        questions.iter().find(|q| q.id == *id).is_some_and(|q| {
            (q.kind == FieldKind::Checkbox || values.len() <= 1)
                && (!q.kind.has_options() || values.iter().all(|v| q.options.contains(v)))
        })
    })
}

/// Ids de las preguntas cuya respuesta cambió frente a la inspección anterior.
pub fn changed(questions: &[Question], previous: &Answers, current: &Answers) -> Vec<String> {
    questions
        .iter()
        .filter(|q| {
            let norm = |a: &Answers| {
                let mut v: Vec<String> = a.get(&q.id).cloned().unwrap_or_default();
                v.retain(|s| !s.trim().is_empty());
                v.sort();
                v
            };
            norm(previous) != norm(current)
        })
        .map(|q| q.id.clone())
        .collect()
}

/// Formulario de ejemplo que se crea con cada cuenta.
pub fn sample_form() -> (String, String, Vec<Question>) {
    let yes_no = || vec!["Sí".to_string(), "No".to_string()];
    (
        "Inspección básica del vehículo".into(),
        "Use este formulario para una verificación rápida antes de usar el vehículo.".into(),
        vec![
            Question {
                id: "q1".into(),
                label: "¿El documento del vehículo está disponible?".into(),
                kind: FieldKind::Radio,
                required: true,
                options: yes_no(),
            },
            Question {
                id: "q2".into(),
                label: "¿Los neumáticos están en buen estado?".into(),
                kind: FieldKind::Radio,
                required: true,
                options: yes_no(),
            },
            Question {
                id: "q3".into(),
                label: "¿Se ha verificado el nivel de aceite?".into(),
                kind: FieldKind::Radio,
                required: true,
                options: yes_no(),
            },
            Question {
                id: "q4".into(),
                label: "¿Cuáles de estos elementos NO están funcionando?".into(),
                kind: FieldKind::Checkbox,
                required: false,
                options: vec![
                    "Luces bajas".into(),
                    "Luces altas".into(),
                    "Luz interior".into(),
                    "Luz de freno".into(),
                    "Direccionales".into(),
                ],
            },
            Question {
                id: "q5".into(),
                label: "Otro problema (describa)".into(),
                kind: FieldKind::Textarea,
                required: false,
                options: vec![],
            },
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_answers_of_the_form() {
        let (_, _, qs) = sample_form();
        let answer = |id: &str, v: &[&str]| Answers::from([(id.to_string(), v.iter().map(|s| s.to_string()).collect())]);
        assert!(fits(&qs, &answer("q1", &["Sí"])));
        assert!(fits(&qs, &answer("q4", &["Luces bajas", "Luces altas"])));
        assert!(!fits(&qs, &answer("q1", &["Sí", "No"])));
        assert!(!fits(&qs, &answer("q1", &["Tal vez"])));
        assert!(!fits(&qs, &answer("otra", &["Sí"])));
        assert_eq!(clean(&qs, &answer("q5", &["  rayón "])), answer("q5", &["rayón"]));
        assert!(clean(&qs, &answer("q5", &["  "])).is_empty());
    }

    #[test]
    fn detects_missing_and_changes() {
        let (_, _, qs) = sample_form();
        let mut a = Answers::new();
        a.insert("q1".into(), vec!["Sí".into()]);
        let missing = missing_required(&qs, &a);
        assert_eq!(missing.len(), 2);

        let mut b = a.clone();
        b.insert("q1".into(), vec!["No".into()]);
        assert_eq!(changed(&qs, &a, &b), vec!["q1".to_string()]);
    }
}
