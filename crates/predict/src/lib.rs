//! arb99 predict module

pub mod predictor;

pub use predictor::{PredictionConfig, PredictionOutput, Predictor};

pub fn predict_ping() -> &'static str {
    arb99_common::ping()
}
