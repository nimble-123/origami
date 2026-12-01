REPORT zfix_005.

CLASS lcl_calc DEFINITION.
  PUBLIC SECTION.
    CONSTANTS c_factor TYPE i VALUE 3.
    CLASS-DATA gv_total TYPE i.
    DATA mv_length TYPE i.
    DATA mo_peer TYPE REF TO lcl_calc.
    METHODS run IMPORTING iv_value TYPE i.
ENDCLASS.

CLASS lcl_calc IMPLEMENTATION.
  METHOD run.
    TYPES: BEGIN OF ty_struc,
             component TYPE i,
           END OF ty_struc.
    DATA ls_struc TYPE ty_struc.
    DATA lv_count TYPE i.
    DATA lv_length TYPE i.
    DATA lv_value TYPE i.
    DATA lv_rate TYPE p LENGTH 8 DECIMALS 2.
    DATA lv_date TYPE c LENGTH 8.
    DATA lv_x TYPE string.
    DATA lv_off TYPE i.
    DATA lv_len TYPE i.
    DATA index TYPE i.
    DATA by TYPE i.
    DATA lr_ref TYPE REF TO i.
    DATA bytes_remain TYPE i.
    FIELD-SYMBOLS <ls_row> TYPE ty_struc.
    FIELD-SYMBOLS <lv_sum> TYPE i.

    " the included forms
    ADD 1 TO lv_count.
    ADD 1 TO ls_struc-component.
    add iv_value to lv_value.
    ADD '0.1' TO lv_rate.
    ADD -1 TO lv_count.
    ADD sy-subrc TO lv_count.
    ADD <ls_row>-component TO <lv_sum>.
    ADD 1 TO lv_date+4(2).
    ADD 1 TO lv_x+lv_off(lv_len).
    ADD 1 TO lcl_calc=>gv_total.
    ADD mo_peer->mv_length TO me->mv_length.
    ADD lr_ref->* TO lv_count.
    ADD 1 TO index.
    SUBTRACT mv_length FROM lv_length.
    SUBTRACT lcl_calc=>c_factor FROM lv_count.
    SUBTRACT 255 FROM bytes_remain. " Solix has length 255
    MULTIPLY iv_value BY 2.
    MULTIPLY lv_rate BY lv_value.
    MULTIPLY by BY 2.
    DIVIDE lv_value BY lcl_calc=>c_factor.
    DIVIDE ls_struc-component BY lv_count.
    ADD:
      1 TO lv_count.
    " chains whose colon follows the keyword
    ADD: 1 TO lv_count, 2 TO lv_length.
    SUBTRACT: lv_length FROM lv_count, 1 FROM lv_value.
    MULTIPLY: lv_count BY 2, lv_value BY lv_length.
    DIVIDE: lv_count BY 2, " the comment behind a comma stays behind the period
            lv_value BY 3.

    " pragmas and comments near the anchors
    ADD 1 TO lv_count ##NEEDED.
    " the comment in front of the statement stays
    SUBTRACT 1 FROM lv_count. " and the one behind it
    MULTIPLY lv_count " the comment of the target
      BY 2.
    DIVIDE lv_count BY " the comment of BY
      2.
    ADD 1
      " a comment line of TO
      TO lv_count.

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
  ADD 1 TO lcl_calc=>gv_total.
  add_it 1 lcl_calc=>gv_total.
