REPORT zfix_029.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run IMPORTING iv_a TYPE i.
    METHODS with_cleanup IMPORTING iv_a TYPE i.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    IF iv_a = 1.
      EXIT.
    ENDIF.
    DO 3 TIMES.
      EXIT.
    ENDDO.
    " leave now
    EXIT. " the comment stays
  ENDMETHOD.

  METHOD with_cleanup.
    TRY.
        EXIT.
      CLEANUP.
        EXIT.
    ENDTRY.
  ENDMETHOD.
ENDCLASS.

FORM f.
  DO 3 TIMES.
    EXIT.
  ENDDO.
  EXIT.
ENDFORM.

FORM g.
  EXIT FROM STEP-LOOP.
  EXIT FROM SQL.
  EXIT ##NEEDED.
ENDFORM.

START-OF-SELECTION.
  EXIT.
