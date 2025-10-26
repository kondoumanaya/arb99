use arb99_common::{now_ms, Arb99Error, DexQuote, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const JUPITER_BASE_URL: &str = "https://quote-api.jup.ag/v6";
const REQUEST_TIMEOUT_MS: u64 = 500;

#[derive(Debug, Serialize)]
pub struct JupiterQuoteParams {
    #[serde(rename = "inputMint")]
    pub input_mint: String,
    #[serde(rename = "outputMint")]
    pub output_mint: String,
    pub amount: String,
    #[serde(rename = "onlyDirectRoutes")]
    pub only_direct_routes: bool,
    #[serde(rename = "slippageBps")]
    pub slippage_bps: u32,
    #[serde(rename = "maxAccounts")]
    pub max_accounts: u32,
}

impl Default for JupiterQuoteParams {
    fn default() -> Self {
        Self {
            input_mint: String::new(),
            output_mint: String::new(),
            amount: String::new(),
            only_direct_routes: true,
            slippage_bps: 30,
            max_accounts: 32,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct JupiterQuoteResponse {
    #[serde(rename = "outAmount")]
    pub out_amount: String,
    #[serde(rename = "routePlan")]
    pub route_plan: Option<Vec<serde_json::Value>>,
}

pub struct H2Client {
    client: Client,
}

impl H2Client {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .http2_prior_knowledge()
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(4)
            .timeout(Duration::from_millis(REQUEST_TIMEOUT_MS))
            .build()
            .map_err(|e| Arb99Error::Network(format!("Failed to create HTTP client: {}", e)))?;

        Ok(Self { client })
    }

    pub async fn get_quote(&self, params: &JupiterQuoteParams) -> Result<DexQuote> {
        let request_ts = now_ms();

        let url = format!("{}/quote", JUPITER_BASE_URL);

        let response = self
            .client
            .get(&url)
            .query(&[
                ("inputMint", params.input_mint.as_str()),
                ("outputMint", params.output_mint.as_str()),
                ("amount", params.amount.as_str()),
                (
                    "onlyDirectRoutes",
                    if params.only_direct_routes {
                        "true"
                    } else {
                        "false"
                    },
                ),
                ("slippageBps", &params.slippage_bps.to_string()),
                ("maxAccounts", &params.max_accounts.to_string()),
            ])
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    Arb99Error::Timeout("Jupiter API timeout".to_string())
                } else if e.status() == Some(reqwest::StatusCode::TOO_MANY_REQUESTS) {
                    Arb99Error::RateLimit
                } else {
                    Arb99Error::Network(format!("Jupiter API error: {}", e))
                }
            })?;

        let status = response.status();
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            return Err(Arb99Error::RateLimit);
        }

        if !status.is_success() {
            return Err(Arb99Error::Network(format!(
                "Jupiter API returned status: {}",
                status
            )));
        }

        let quote_response: JupiterQuoteResponse = response
            .json()
            .await
            .map_err(|e| Arb99Error::Parse(format!("Failed to parse Jupiter response: {}", e)))?;

        let out_amount: u64 = quote_response
            .out_amount
            .parse()
            .map_err(|e| Arb99Error::Parse(format!("Invalid outAmount: {}", e)))?;

        let in_amount: u64 = params
            .amount
            .parse()
            .map_err(|e| Arb99Error::Parse(format!("Invalid amount: {}", e)))?;

        let quote_price = (out_amount as f64) / (in_amount as f64);

        let route_id = format!(
            "JUP:{}",
            quote_response
                .route_plan
                .as_ref()
                .map(|r| r.len().to_string())
                .unwrap_or_else(|| "unknown".to_string())
        );

        let response_ts = now_ms();
        let age_ms = response_ts - request_ts;

        Ok(DexQuote {
            quote_price,
            route_id,
            ts_ms: response_ts,
            age_ms,
        })
    }
}

impl Default for H2Client {
    fn default() -> Self {
        Self::new().expect("Failed to create H2Client")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jupiter_params_default() {
        let params = JupiterQuoteParams::default();
        assert_eq!(params.only_direct_routes, true);
        assert_eq!(params.slippage_bps, 30);
        assert_eq!(params.max_accounts, 32);
    }

    #[tokio::test]
    async fn test_h2_client_creation() {
        let client = H2Client::new();
        assert!(client.is_ok());
    }
}
