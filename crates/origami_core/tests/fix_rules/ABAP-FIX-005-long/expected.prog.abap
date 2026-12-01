REPORT zfix_005.

CLASS lcl_calc DEFINITION.
  PUBLIC SECTION.
    CONSTANTS c_factor TYPE i VALUE 3.

    CLASS-DATA gv_total TYPE i.

    DATA mv_length TYPE i.
    DATA mo_peer   TYPE REF TO lcl_calc.

    METHODS run
      IMPORTING iv_value TYPE i.
ENDCLASS.


CLASS lcl_calc IMPLEMENTATION.
  METHOD run.
    TYPES: BEGIN OF ty_struc,
             component TYPE i,
           END OF ty_struc.
    DATA ls_struc     TYPE ty_struc.
    DATA lv_count     TYPE i.
    DATA lv_length    TYPE i.
    DATA lv_value     TYPE i.
    DATA lv_rate      TYPE p LENGTH 8 DECIMALS 2.
    DATA lv_date      TYPE c LENGTH 8.
    DATA lv_x         TYPE string.
    DATA lv_off       TYPE i.
    DATA lv_len       TYPE i.
    DATA index        TYPE i.
    DATA by           TYPE i.
    DATA lr_ref       TYPE REF TO i.
    DATA bytes_remain TYPE i.
    FIELD-SYMBOLS <ls_row> TYPE ty_struc.
    FIELD-SYMBOLS <lv_sum> TYPE i.

    " the included forms
    lv_count = lv_count + 1.
    ls_struc-component = ls_struc-component + 1.
    lv_value = lv_value + iv_value.
    lv_rate = lv_rate + '0.1'.
    lv_count = lv_count + -1.
    lv_count = lv_count + sy-subrc.
    <lv_sum> = <lv_sum> + <ls_row>-component.
    lv_date+4(2) = lv_date+4(2) + 1.
    lv_x+lv_off(lv_len) = lv_x+lv_off(lv_len) + 1.
    lcl_calc=>gv_total = lcl_calc=>gv_total + 1.
    me->mv_length = me->mv_length + mo_peer->mv_length.
    lv_count = lv_count + lr_ref->*.
    index = index + 1.
    lv_length = lv_length - mv_length.
    lv_count = lv_count - lcl_calc=>c_factor.
    bytes_remain = bytes_remain - 255. " Solix has length 255
    iv_value = iv_value * 2.
    lv_rate = lv_rate * lv_value.
    by = by * 2.
    lv_value = lv_value / lcl_calc=>c_factor.
    ls_struc-component = ls_struc-component / lv_count.
    ADD: 1 TO lv_count.
    " chains whose colon follows the keyword
    lv_count = lv_count + 1.
    lv_length = lv_length + 2.
    lv_count = lv_count - lv_length.
    lv_value = lv_value - 1.
    lv_count = lv_count * 2.
    lv_value = lv_value * lv_length.
    lv_count = lv_count / 2. " the comment behind a comma stays behind the period
    lv_value = lv_value / 3.

    " pragmas and comments near the anchors
    lv_count = lv_count + 1 ##NEEDED.
    " the comment in front of the statement stays
    lv_count = lv_count - 1. " and the one behind it
    lv_count " the comment of the target
    = lv_count * 2.
    lv_count " the comment of BY
    = lv_count / 2.
    " a comment line of TO
    lv_count = lv_count + 1.

    " forms that stay as written
    ADD 10 TO: lv_count, lv_length.
    ADD: 1 TO lv_count, get_count( ) TO lv_length.
    ADD: 1 TO lv_count, lv_length THEN lv_value UNTIL lv_off GIVING lv_len.
    ADD: 1 TO lv_count, 2 TO lv_length ##NEEDED.
    ADD: 1 TO lv_count, " the comment
         2 " of the source
           TO lv_length.
    ADD lv_count THEN lv_length UNTIL lv_value GIVING lv_off.
    ADD lv_count THEN lv_length UNTIL lv_value TO lv_off.
    ADD lv_count + 1 TO lv_length.
    ADD get_count( ) TO lv_length.
    DIVIDE lv_count BY get_count( ).
    ADD lv_count TO ls_struc-component[ 1 ].
    ADD 1 TO 2.
    MULTIPLY 2 BY lv_count.
    ADD 1 ##NEEDED TO lv_count.
    ADD 1 " one more
      TO lv_count.
    SUBTRACT 1 " one less
      FROM lv_count.
    ADD-CORRESPONDING ls_struc TO ls_struc.
    lv_count = lv_count + 1.
  ENDMETHOD.
ENDCLASS.

DEFINE add_it.
  ADD &1 TO &2.
END-OF-DEFINITION.

START-OF-SELECTION.
  lcl_calc=>gv_total = lcl_calc=>gv_total + 1.
  add_it 1 lcl_calc=>gv_total.
