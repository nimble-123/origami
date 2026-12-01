REPORT zfix_031.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING iv_a TYPE i.

    METHODS nested
      IMPORTING iv_a TYPE i.

    METHODS kept
      IMPORTING iv_a TYPE i.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    " the example: eight statements in the block
    lv_count = lv_count + 1.
    IF iv_a >= 5.
      RETURN.
    ENDIF.
    a = 1.
    b = 2.
    c = 3.
    d = 4.
    e = 5.
    f = 6.
    g = 7.
    h = 8.
  ENDMETHOD.

  METHOD nested.
    " guard
    IF iv_a IS INITIAL. " why
      RETURN.
    ENDIF.
    a = 1.
    b = 2.
    IF iv_a NOT BETWEEN 1 AND 5.
      RETURN.
    ENDIF.
    c = 3.
    d = 4.
    e = 5.
    f = 6.
    g = 7.
    h = 8.
    i = 9.
    j = 10.
  " the end
  ENDMETHOD.

  METHOD kept.
    DATA a TYPE i.
    DATA b TYPE i.
    DATA c TYPE i.
    DATA d TYPE i.
    DATA e TYPE i.
    DATA f TYPE i.
    DATA g TYPE i.
    DATA h TYPE i.

    " ELSE: condition 1
    IF iv_a < 5.
      a = 1.
      b = 2.
      c = 3.
      d = 4.
      e = 5.
      f = 6.
      g = 7.
      h = 8.
    ELSE.
      a = 2.
    ENDIF.
    " too small, exceptional logic, a data object, a comment inside
    IF iv_a = 3.
      a = 1.
    ENDIF.
    IF iv_a = 4.
      a = 1.
      b = 2.
      c = 3.
      d = 4.
      e = 5.
      f = 6.
      g = 7.
      MESSAGE e001(zz).
    ENDIF.
    IF iv_a.
      a = 1.
      b = 2.
      c = 3.
      d = 4.
      e = 5.
      f = 6.
      g = 7.
      h = 8.
    ENDIF.
    IF     iv_a = 5 " five
       AND a    = 1.
      a = 1.
      b = 2.
      c = 3.
      d = 4.
      e = 5.
      f = 6.
      g = 7.
      h = 8.
    ENDIF.
  ENDMETHOD.
ENDCLASS.

FORM f USING iv_a TYPE i.
  DATA lv_x TYPE i.

  lv_x = 1.
  IF iv_a NOT IN gt_range.
    RETURN.
  ENDIF.
  lv_x = 1.
  lv_x = 2.
  lv_x = 3.
  lv_x = 4.
  lv_x = 5.
  lv_x = 6.
  lv_x = 7.
  lv_x = 8.
ENDFORM.

START-OF-SELECTION.
  IF sy-subrc = 0.
    gv_x = 1.
    gv_x = 2.
    gv_x = 3.
    gv_x = 4.
    gv_x = 5.
    gv_x = 6.
    gv_x = 7.
    gv_x = 8.
  ENDIF.
