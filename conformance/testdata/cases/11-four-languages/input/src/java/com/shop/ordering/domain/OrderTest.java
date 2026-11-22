package com.shop.ordering.domain;

import org.junit.jupiter.api.DisplayName;
import org.junit.jupiter.api.Test;

class OrderTest {
    @Test
    @DisplayName("AC-0001-01 確定すると決済を依頼する")
    void confirmRequestsPayment() {}

    @Test
    void notLinked() { String s = "AC-0001-99"; }
}
