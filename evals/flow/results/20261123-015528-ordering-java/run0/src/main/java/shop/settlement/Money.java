package shop.settlement;

/** 精算の金額（円、整数）。1 円未満は切り捨てる（円の整数ではそのまま）。 */
public record Money(int yen) {}
