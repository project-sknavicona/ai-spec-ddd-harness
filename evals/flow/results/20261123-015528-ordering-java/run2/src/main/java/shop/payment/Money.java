package shop.payment;

/** 金額（円・整数）。payment では注文の税込み額の合計を、そのまま承認額とする（丸めの規約は half_up・per_total だが、整数なので値は変わらない）。 */
public record Money(int yen) {}
