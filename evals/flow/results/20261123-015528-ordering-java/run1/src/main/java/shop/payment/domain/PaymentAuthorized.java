package shop.payment.domain;

/** 決済が承認された（公開イベント、版 1）。 */
public record PaymentAuthorized(String orderId, Money amount) {}
