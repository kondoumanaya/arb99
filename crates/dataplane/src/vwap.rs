use crate::orderbook::OrderBook;
use arb99_common::{CexQuote, Quantity, Result, Side};

pub struct VwapCalculator;

impl VwapCalculator {
    pub fn calculate(book: &OrderBook, side: Side, qty: Quantity) -> Result<CexQuote> {
        let vwap = book.calculate_vwap(side, qty)?;
        let ts_ms = book.last_update_ts();

        Ok(CexQuote { vwap, qty, ts_ms })
    }

    pub fn calculate_both_sides(
        book: &OrderBook,
        qty: Quantity,
    ) -> (Result<CexQuote>, Result<CexQuote>) {
        let buy_vwap = Self::calculate(book, Side::Buy, qty);
        let sell_vwap = Self::calculate(book, Side::Sell, qty);
        (buy_vwap, sell_vwap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::orderbook::OrderBook;

    #[test]
    fn test_vwap_calculator() {
        let mut book = OrderBook::new();
        book.update_ask(100.0, 10.0);
        book.update_ask(101.0, 10.0);
        book.update_bid(99.0, 10.0);
        book.update_bid(98.0, 10.0);

        let buy_quote = VwapCalculator::calculate(&book, Side::Buy, 15.0).unwrap();
        let expected_buy = (10.0 * 100.0 + 5.0 * 101.0) / 15.0;
        assert!((buy_quote.vwap - expected_buy).abs() < 0.01);
        assert_eq!(buy_quote.qty, 15.0);

        let sell_quote = VwapCalculator::calculate(&book, Side::Sell, 15.0).unwrap();
        let expected_sell = (10.0 * 99.0 + 5.0 * 98.0) / 15.0;
        assert!((sell_quote.vwap - expected_sell).abs() < 0.01);
        assert_eq!(sell_quote.qty, 15.0);
    }

    #[test]
    fn test_calculate_both_sides() {
        let mut book = OrderBook::new();
        book.update_ask(100.0, 10.0);
        book.update_bid(99.0, 10.0);

        let (buy_result, sell_result) = VwapCalculator::calculate_both_sides(&book, 5.0);
        assert!(buy_result.is_ok());
        assert!(sell_result.is_ok());
    }
}
