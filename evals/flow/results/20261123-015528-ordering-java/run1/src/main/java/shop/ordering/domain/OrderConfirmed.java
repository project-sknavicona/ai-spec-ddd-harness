package shop.ordering.domain;

/** 注文が確定した（公開イベント、版 1）。 */
public record OrderConfirmed(String orderId, Money amount) {}
