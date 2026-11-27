package shop.acceptance;

/** 明細。price は税抜きの単価（円）、qty は数量。 */
public record Line(int price, int qty) {}
