REPORT zfix_007.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS is_valid
      RETURNING VALUE(rv_ok) TYPE abap_bool.

    METHODS run
      IMPORTING iv_status    TYPE i
      RETURNING VALUE(rv_ok) TYPE abap_bool.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD is_valid.
  ENDMETHOD.

  METHOD run.
    TYPES: BEGIN OF ty_row,
             id     TYPE i,
             status TYPE i,
             group  TYPE i,
           END OF ty_row.
    DATA lt_itab   TYPE STANDARD TABLE OF ty_row WITH EMPTY KEY.
    DATA lt_result TYPE STANDARD TABLE OF ty_row WITH EMPTY KEY.
    DATA ls_wa     TYPE ty_row.
    DATA lv_cond   TYPE string.
    DATA lv_flag   TYPE abap_bool.
    DATA lv_text   TYPE string.
    DATA lv_x      TYPE abap_bool.
    DATA a         TYPE i.
    DATA b         TYPE i.
    DATA c         TYPE i.
    DATA d         TYPE i.

    " the included forms
    IF sy-subrc <> 0.
      a = 1.
    ELSEIF a = b AND c = d.
      a = 2.
    ENDIF.

    IF iv_status IS NOT INITIAL AND ( iv_status = 200 OR iv_status = 201 ).
      a = 3.
    ENDIF.

    IF is_valid( ).
      a = 4.
    ENDIF.

    IF me->is_valid( ).
      a = 5.
    ENDIF.

    IF NOT a IS INITIAL.
      a = 6.
    ENDIF.

    WHILE a < 10.
      a = a + 1.
    ENDWHILE.

    CHECK a = b.
    ASSERT a = a.
    DELETE lt_itab WHERE status GE 200 AND status LT 300.
    LOOP AT lt_itab INTO ls_wa WHERE id = 1 GROUP BY ls_wa-group INTO DATA(group).
    ENDLOOP.
    MODIFY lt_itab FROM ls_wa TRANSPORTING status WHERE id = 1.

    SELECT id FROM zitems WHERE id >= 1 AND id <= 4 INTO TABLE @DATA(lt_ids).
    SELECT a~id FROM zitems AS a INNER JOIN zother AS o ON a~id = o~id INTO TABLE @lt_ids.

    a = COND #( WHEN a = b
                THEN 1
                ELSE 2 ).
    lv_x = xsdbool( a < b ).
    lv_x = boolc( a < b AND c > d ).
    IF a = xsdbool( b < c ).
      a = 7.
    ENDIF.

    " comments and pragmas near the anchors
    IF " still needed?
      a = b.
      a = 8.
    ENDIF.
    IF a = b ##NEEDED.
      a = 9.
    ENDIF.
    IF a = b. " the whole condition
      a = 11.
    ENDIF.

    " forms that stay as written
    IF ( a = b ) AND ( c = d ).
      a = 12.
    ENDIF.
    IF a = b AND ( c = d OR a = d ).
      a = 13.
    ENDIF.
    IF ( a + b ) = c.
      a = 14.
    ENDIF.
    IF NOT ( a = b ).
      a = 15.
    ENDIF.
    IF ( ( a = b ) ).
      a = 16.
    ENDIF.
    IF ( lv_flag ).
      a = 17.
    ENDIF.
    LOOP AT lt_itab INTO ls_wa WHERE (lv_cond).
    ENDLOOP.
    LOOP AT lt_itab INTO ls_wa WHERE ( lv_cond ).
    ENDLOOP.
    lt_result = VALUE #( FOR w IN lt_itab WHERE ( id = 1 )
                         ( w ) ).
    lt_result = FILTER #( lt_itab WHERE ( id = 1 ) ).
    IF ( a = b " still needed?
      ).
      a = 18.
    ENDIF.
    IF ( a = b
      " the period is glued to the bracket
      ).
      a = 10.
    ENDIF.
    IF a = b. " no brackets
      a = 19.
    ENDIF.
    SELECT id FROM zitems WHERE id IN ( SELECT id FROM zother WHERE ( flag = 'X' ) ) INTO TABLE @lt_ids.
  ENDMETHOD.
ENDCLASS.

DEFINE check_it.
  IF ( &1 = &2 ).
  ENDIF.
END-OF-DEFINITION.
