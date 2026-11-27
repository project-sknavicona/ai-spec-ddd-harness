package shop.ordering.domain;

/** 明細。price は税抜きの単価（円）、qty は数量。 */
public record OrderLine(int price, int qty) {}
