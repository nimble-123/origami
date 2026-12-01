REPORT zfix_028.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run IMPORTING iv_a TYPE i
                          iv_b TYPE i
                          it_booking TYPE STANDARD TABLE
                EXPORTING et_messages TYPE STANDARD TABLE.
    METHODS start_only IMPORTING it_items TYPE STANDARD TABLE.
    METHODS first_ok IMPORTING iv_a TYPE i.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lv_x TYPE i.
    CHECK iv_a IS NOT INITIAL.
    lv_x = 1.
    CHECK lv_x EQ iv_b.
    CLEAR et_messages.
    CHECK it_booking IS NOT INITIAL.
    DATA(lv_n) = lines( it_booking ).
    CHECK lv_n > 0.
    ASSERT lv_n > 0.
    CHECK lv_n < 100.
    " a comment line stays, as does one behind the period
    CHECK lv_n <> 5. " five is special
    TRY.
        CHECK lv_n = 7.
      CLEANUP.
        CHECK lv_n = 8.
    ENDTRY.
    IF lv_n = 3.
      CHECK lv_n = 9.
    ENDIF.
    LOOP AT it_booking TRANSPORTING NO FIELDS.
      CHECK lv_n = 10.
    ENDLOOP.
    CHECK lv_n = 1 " no
      AND lv_x = 2.
    CHECK.
    CHECK: lv_n = 1, lv_x = 2.
    CHECK SELECT-OPTIONS.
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
  CHECK lv_x = 1.
ENDFORM.

START-OF-SELECTION.
  DATA gv_x TYPE i.
  gv_x = 1.
  CHECK gv_x = 1.
