package shop.settlement.domain;

/** 精算が計上された（公開イベント、版 1）。 */
public record SettlementRecorded(String orderId, Money amount) {}
