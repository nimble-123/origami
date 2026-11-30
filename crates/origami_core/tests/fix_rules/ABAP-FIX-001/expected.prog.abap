REPORT zfix_001.

SELECT-OPTIONS s_date FOR sy-datum DEFAULT sy-datum OPTION eq SIGN i.
PARAMETERS p_flag TYPE abap_bool DEFAULT abap_false.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING iv_min       TYPE i
      RETURNING VALUE(rv_ok) TYPE abap_bool.

    METHODS check
      IMPORTING a TYPE i
                b TYPE i.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD check.
  ENDMETHOD.

  METHOD run.
    TYPES: BEGIN OF ty_item,
             id     TYPE i,
             amount TYPE i,
           END OF ty_item.
    DATA lt_items TYPE STANDARD TABLE OF ty_item WITH EMPTY KEY.
    DATA ls_item  TYPE ty_item.
    DATA lv_count TYPE i.
    DATA lv_f     TYPE c LENGTH 1.
    DATA eq       TYPE i.
    DATA ne       TYPE i.

    " the included forms
    IF iv_min = 0 OR lv_count <> 10.
      lv_count = 1.
    ELSEIF iv_min > lv_count AND lv_count <= 5.
      lv_count = 2.
    ENDIF.

    IF iv_min >= 3 AND lv_count < 7.
      lv_count = 3.
    ENDIF.

    WHILE lv_count < 10.
      lv_count = lv_count + 1.
    ENDWHILE.

    CHECK: sy-subrc = 0, lv_count < 10.
    CHECK        iv_min   <> 4
             AND lv_count >= 2
          OR lv_count <= 8.
    ASSERT lv_count >= 0.

    LOOP AT lt_items INTO ls_item WHERE amount >= iv_min AND id <> 0.
      lv_count = lv_count + ls_item-amount.
    ENDLOOP.

    DELETE lt_items WHERE id = 0.

    SELECT a~id,
           b~amount
      FROM zitems AS a
      INNER JOIN zamounts AS b ON a~id = b~id
      WHERE a~flag <> @lv_f
      INTO TABLE @DATA(lt_rows).

    rv_ok = xsdbool( lines( lt_items ) > 0 ).
    rv_ok = boolc( lv_count = 0 OR lv_count <> 1 ).
    lv_count = COND #( WHEN iv_min = 1 THEN 2
                       WHEN iv_min > 5 THEN 3
                       ELSE                 4 ).

    " comments and pragmas near the operator
    IF lv_count = " the limit
      10.
      lv_count = 0.
    ENDIF.
    IF lv_count = ##NEEDED 11.
      lv_count = 0.
    ENDIF.

    " names that are spelled like operators
    IF lt_items[ 1 ]-id = lt_items[ 2 ]-id.
      lv_count = 0.
    ENDIF.

    " not rewritten: out of scope, or not a comparison
    IF eq EQ 1.
      lv_count = 0.
    ENDIF.
    IF lv_count EQ ne.
      lv_count = 0.
    ENDIF.
    READ TABLE lt_items INTO ls_item WITH KEY id EQ 1.
    check( a = 1
           b = 2 ).
    SUBMIT zreport WITH p_flag EQ abap_true AND RETURN.
    SELECT * FROM zitems INTO TABLE @lt_rows UP TO lv_count ROWS.
    lv_count = 5.
  ENDMETHOD.
ENDCLASS.
