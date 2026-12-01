REPORT zfix_006.

CLASS lcl_stats DEFINITION.
  PUBLIC SECTION.
    CONSTANTS c_seconds_per_day TYPE i VALUE 86400.
    CLASS-DATA gv_total TYPE i.
    DATA mv_length TYPE i.
    DATA mo_peer TYPE REF TO lcl_stats.
    METHODS run IMPORTING iv_days TYPE i iv_base TYPE i.
    METHODS get_next RETURNING VALUE(rv_next) TYPE i.
ENDCLASS.

CLASS lcl_stats IMPLEMENTATION.
  METHOD get_next.
    rv_next = 1.
  ENDMETHOD.

  METHOD run.
    TYPES: BEGIN OF ty_line,
             x TYPE i,
           END OF ty_line.
    DATA lv_length TYPE i.
    DATA lv_count TYPE i.
    DATA lv_value TYPE i.
    DATA lv_offset TYPE i.
    DATA lv_len TYPE i.
    DATA lv_sum TYPE i.
    DATA lv_x TYPE i.
    DATA lv_time TYPE i.
    DATA lv_total TYPE i.
    DATA lv_date TYPE c LENGTH 8.
    DATA date_to TYPE d.
    DATA lt_tab TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA lt_lines TYPE STANDARD TABLE OF ty_line WITH EMPTY KEY.
    DATA group TYPE i.
    DATA a TYPE i.
    DATA b TYPE i.
    DATA c TYPE i.
    FIELD-SYMBOLS <ls_line> TYPE ty_line.

    " the four operators
    lv_count = lv_count + 1.
    lv_count = lv_count - 1.
    lv_count = lv_count * 2.
    lv_count = lv_count / 2.

    " targets of every kind
    lv_length = lv_length - mo_peer->mv_length.
    <ls_line>-x = <ls_line>-x / lcl_stats=>c_seconds_per_day.
    lcl_stats=>gv_total = lcl_stats=>gv_total + 1.
    me->mv_length = me->mv_length + iv_days.
    lv_date+4(2) = lv_date+4(2) - 1.
    date_to = date_to - date_to+6(2).
    sy-index = sy-index + 1.
    group = group + 1.
    A = a + 1.

    " the rest R
    lv_count = lv_count + lines( lt_tab ) * 2.
    lv_time = lv_time - iv_days * c_seconds_per_day.
    lv_value = lv_value * iv_base ** 2.
    lv_offset = lv_offset + ( lv_len - 1 ).
    lv_x = lv_x - -1.
    a = a + b * c.
    a = a - b MOD c.
    a = a * b ** c ** 2.

    " pragmas and comments
    lv_total = lv_total + 1 ##NEEDED.
    lv_sum = lv_sum " running total
      + lv_count.

    " as written: priority, constructor expressions, calls, other targets
    a = a + b - c.
    a = a - b - c.
    a = a * b / c.
    a = a * b + c.
    a = a + - b.
    a = a + COND #( WHEN b = 1 THEN 2 ELSE 3 ).
    a = a + b * CONV #( c ).
    a = a + lines( lt_tab ).
    a = a + get_next( ).
    a = a + lt_tab[ 1 ].
    a = a * ( -1 ).
    lv_length = lv_length - lv_offset.
    a = b + a.
    a = 2 * a.
    lt_lines[ 1 ]-x = lt_lines[ 1 ]-x + 1.
    lv_value = lv_value && lv_x.
    a += b - c.
  ENDMETHOD.
ENDCLASS.
