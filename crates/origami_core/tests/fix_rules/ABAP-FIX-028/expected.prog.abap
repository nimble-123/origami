REPORT zfix_028.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING iv_a        TYPE i
                iv_b        TYPE i
                it_booking  TYPE STANDARD TABLE
      EXPORTING et_messages TYPE STANDARD TABLE.

    METHODS start_only
      IMPORTING it_items TYPE STANDARD TABLE.

    METHODS first_ok
      IMPORTING iv_a TYPE i.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lv_x TYPE i.

    CHECK iv_a IS NOT INITIAL.
    lv_x = 1.
    IF lv_x <> iv_b.
      RETURN.
    ENDIF.
    CLEAR et_messages.
    IF it_booking IS INITIAL.
      RETURN.
    ENDIF.
    DATA(lv_n) = lines( it_booking ).
    IF lv_n <= 0.
      RETURN.
    ENDIF.
    ASSERT lv_n > 0.
    IF lv_n >= 100.
      RETURN.
    ENDIF.
    " a comment line stays, as does one behind the period
    IF lv_n = 5. " five is special
      RETURN.
    ENDIF.
    TRY.
        IF lv_n <> 7.
          RETURN.
        ENDIF.
      CLEANUP.
        CHECK lv_n = 8.
    ENDTRY.
    IF lv_n = 3.
      IF lv_n <> 9.
        RETURN.
      ENDIF.
    ENDIF.
    LOOP AT it_booking TRANSPORTING NO FIELDS.
      CHECK lv_n = 10.
    ENDLOOP.
    CHECK     lv_n = 1 " no
          AND lv_x = 2.
    CHECK.
    CHECK: lv_n = 1, lv_x = 2.
    CHECK select-options.
  ENDMETHOD.

  METHOD start_only.
    DATA lt_ids TYPE STANDARD TABLE OF i WITH EMPTY KEY.

    CHECK it_items IS NOT INITIAL.
  ENDMETHOD.

  METHOD first_ok.
    CHECK iv_a > 0.
    CHECK iv_a < 9.
  ENDMETHOD.
ENDCLASS.

FORM check_form USING iv_a TYPE i.
  DATA lv_x TYPE i.

  lv_x = iv_a.
  IF lv_x <> 1.
    RETURN.
  ENDIF.
ENDFORM.

START-OF-SELECTION.
  DATA gv_x TYPE i.
  gv_x = 1.
  CHECK gv_x = 1.
