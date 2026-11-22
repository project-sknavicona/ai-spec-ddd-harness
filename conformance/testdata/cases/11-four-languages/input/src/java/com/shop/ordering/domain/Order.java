package com.shop.ordering.domain;

import java.util.List;
import com.shop.ordering.infrastructure.OrderDao;
// import com.shop.ordering.infrastructure.Hidden;  コメントの中は依存にならない
import org.springframework.beans.factory.annotation.Autowired;

/* import com.shop.ordering.infrastructure.Hidden2; */
public class Order extends com.shop.ordering.infrastructure.BaseEntity implements Comparable<Order> {
    private static final String NOTE = "import com.shop.ordering.infrastructure.Hidden3;";
    @Autowired private OrderDao dao;
    public int compareTo(Order o) { return 0; }
}
