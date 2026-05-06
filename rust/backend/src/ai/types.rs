use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AiContext {
    pub organization_id: Uuid,
    pub user_id: Option<Uuid>,
}

impl AiContext {
    pub fn new(organization_id: Uuid, user_id: Option<Uuid>) -> Self {
        Self {
            organization_id,
            user_id,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AiUsage {
    pub input_tokens: i32,
    pub output_tokens: i32,
    pub total_tokens: i32,
    pub cost_usd: f64,
}

impl Default for AiUsage {
    fn default() -> Self {
        Self {
            input_tokens: 0,
            output_tokens: 0,
            total_tokens: 0,
            cost_usd: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GenerateTextInput {
    pub context: AiContext,
    pub prompt: String,
    pub system_prompt: Option<String>,
    pub model: Option<String>,
    pub temperature: Option<f64>,
    pub metadata: Option<Value>,
}

#[derive(Clone, Debug)]
pub struct GenerateJsonInput {
    pub context: AiContext,
    pub prompt: String,
    pub system_prompt: Option<String>,
    pub model: Option<String>,
    pub temperature: Option<f64>,
    pub output_schema: Option<Value>,
    pub metadata: Option<Value>,
}

#[derive(Clone, Debug)]
pub struct EmbedInput {
    pub context: AiContext,
    pub input: Vec<String>,
    pub model: Option<String>,
    pub metadata: Option<Value>,
}

#[derive(Clone, Debug)]
pub struct TranscribeInput {
    pub context: AiContext,
    pub bytes: Vec<u8>,
    pub filename: String,
    pub mime_type: String,
    pub model: Option<String>,
    pub metadata: Option<Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TextResult {
    pub provider: String,
    pub model: String,
    pub text: String,
    pub usage: AiUsage,
    pub latency_ms: i32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct JsonResult {
    pub provider: String,
    pub model: String,
    pub text: String,
    pub json: Value,
    pub usage: AiUsage,
    pub latency_ms: i32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmbedResult {
    pub provider: String,
    pub model: String,
    pub embeddings: Vec<Vec<f32>>,
    pub usage: AiUsage,
    pub latency_ms: i32,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TranscribeResult {
    pub provider: String,
    pub model: String,
    pub text: String,
    pub usage: AiUsage,
    pub latency_ms: i32,
}
