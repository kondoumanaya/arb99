use arb99_common::{now_ms, Arb99Error, Price, Quantity, Result, Side, TimestampMs};
use std::collections::VecDeque;

const MAX_LEVELS: usize = 100;

#[derive(Debug, Clone)]
pub struct PriceLevel {
    pub price: Price,
    pub qty: Quantity,
}

#[derive(Debug)]
pub struct OrderBook {
    bids: VecDeque<PriceLevel>,
    asks: VecDeque<PriceLevel>,
    last_update_ts: TimestampMs,
    sequence: u64,
}

impl OrderBook {
    pub fn new() -> Self {
        Self {
            bids: VecDeque::with_capacity(MAX_LEVELS),
            asks: VecDeque::with_capacity(MAX_LEVELS),
            last_update_ts: now_ms(),
            sequence: 0,
        }
    }

    pub fn update_bid(&mut self, price: Price, qty: Quantity) {
        self.last_update_ts = now_ms();
        self.sequence += 1;

        if qty == 0.0 {
            self.bids.retain(|level| level.price != price);
            return;
        }

        let mut inserted = false;
        for (i, level) in self.bids.iter_mut().enumerate() {
            if level.price == price {
                level.qty = qty;
                inserted = true;
                break;
            } else if level.price < price {
                self.bids.insert(i, PriceLevel { price, qty });
                inserted = true;
                break;
            }
        }

        if !inserted {
            self.bids.push_back(PriceLevel { price, qty });
        }

        if self.bids.len() > MAX_LEVELS {
            self.bids.truncate(MAX_LEVELS);
        }
    }

    pub fn update_ask(&mut self, price: Price, qty: Quantity) {
        self.last_update_ts = now_ms();
        self.sequence += 1;

        if qty == 0.0 {
            self.asks.retain(|level| level.price != price);
            return;
        }

        let mut inserted = false;
        for (i, level) in self.asks.iter_mut().enumerate() {
            if level.price == price {
                level.qty = qty;
                inserted = true;
                break;
            } else if level.price > price {
                self.asks.insert(i, PriceLevel { price, qty });
                inserted = true;
                break;
            }
        }

        if !inserted {
            self.asks.push_back(PriceLevel { price, qty });
        }

        if self.asks.len() > MAX_LEVELS {
            self.asks.truncate(MAX_LEVELS);
        }
    }

    pub fn calculate_vwap(&self, side: Side, qty: Quantity) -> Result<Price> {
        let levels = match side {
            Side::Buy => &self.asks,
            Side::Sell => &self.bids,
        };

        if levels.is_empty() {
            return Err(Arb99Error::Orderbook("Empty orderbook".to_string()));
        }

        let mut remaining_qty = qty;
        let mut total_cost = 0.0;
        let mut filled_qty = 0.0;

        for level in levels.iter() {
            if remaining_qty <= 0.0 {
                break;
            }

            let fill_qty = remaining_qty.min(level.qty);
            total_cost += fill_qty * level.price;
            filled_qty += fill_qty;
            remaining_qty -= fill_qty;
        }

        if filled_qty < qty * 0.99 {
            return Err(Arb99Error::Orderbook(format!(
                "Insufficient liquidity: requested {}, filled {}",
                qty, filled_qty
            )));
        }

        Ok(total_cost / filled_qty)
    }

    pub fn get_best_bid(&self) -> Option<&PriceLevel> {
        self.bids.front()
    }

    pub fn get_best_ask(&self) -> Option<&PriceLevel> {
        self.asks.front()
    }

    pub fn get_mid_price(&self) -> Option<Price> {
        match (self.get_best_bid(), self.get_best_ask()) {
            (Some(bid), Some(ask)) => Some((bid.price + ask.price) / 2.0),
            _ => None,
        }
    }

    pub fn get_spread_bp(&self) -> Option<i64> {
        match (self.get_best_bid(), self.get_best_ask()) {
            (Some(bid), Some(ask)) => Some(((ask.price - bid.price) / bid.price * 10000.0) as i64),
            _ => None,
        }
    }

    pub fn last_update_ts(&self) -> TimestampMs {
        self.last_update_ts
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    pub fn clear(&mut self) {
        self.bids.clear();
        self.asks.clear();
        self.last_update_ts = now_ms();
        self.sequence = 0;
    }
}

impl Default for OrderBook {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_orderbook_update_bid() {
        let mut book = OrderBook::new();
        book.update_bid(100.0, 10.0);
        book.update_bid(99.0, 5.0);
        book.update_bid(101.0, 8.0);

        assert_eq!(book.bids.len(), 3);
        assert_eq!(book.get_best_bid().unwrap().price, 101.0);
    }

    #[test]
    fn test_orderbook_update_ask() {
        let mut book = OrderBook::new();
        book.update_ask(100.0, 10.0);
        book.update_ask(101.0, 5.0);
        book.update_ask(99.0, 8.0);

        assert_eq!(book.asks.len(), 3);
        assert_eq!(book.get_best_ask().unwrap().price, 99.0);
    }

    #[test]
    fn test_orderbook_remove_level() {
        let mut book = OrderBook::new();
        book.update_bid(100.0, 10.0);
        book.update_bid(99.0, 5.0);
        assert_eq!(book.bids.len(), 2);

        book.update_bid(100.0, 0.0);
        assert_eq!(book.bids.len(), 1);
        assert_eq!(book.get_best_bid().unwrap().price, 99.0);
    }

    #[test]
    fn test_vwap_calculation() {
        let mut book = OrderBook::new();
        book.update_ask(100.0, 10.0);
        book.update_ask(101.0, 10.0);
        book.update_ask(102.0, 10.0);

        let vwap = book.calculate_vwap(Side::Buy, 15.0).unwrap();
        let expected = (10.0 * 100.0 + 5.0 * 101.0) / 15.0;
        assert!((vwap - expected).abs() < 0.01);
    }

    #[test]
    fn test_vwap_insufficient_liquidity() {
        let mut book = OrderBook::new();
        book.update_ask(100.0, 5.0);

        let result = book.calculate_vwap(Side::Buy, 100.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_mid_price() {
        let mut book = OrderBook::new();
        book.update_bid(99.0, 10.0);
        book.update_ask(101.0, 10.0);

        let mid = book.get_mid_price().unwrap();
        assert_eq!(mid, 100.0);
    }

    #[test]
    fn test_spread_bp() {
        let mut book = OrderBook::new();
        book.update_bid(100.0, 10.0);
        book.update_ask(101.0, 10.0);

        let spread = book.get_spread_bp().unwrap();
        assert_eq!(spread, 100);
    }
}
