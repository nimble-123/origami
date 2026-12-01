REPORT zfix_029.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING iv_a TYPE i.

    METHODS with_cleanup
      IMPORTING iv_a TYPE i.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    IF iv_a = 1.
      RETURN.
    ENDIF.
    DO 3 TIMES.
      EXIT.
    ENDDO.
    " leave now
    RETURN. " the comment stays
  ENDMETHOD.

  METHOD with_cleanup.
    TRY.
        RETURN.
      CLEANUP.
        EXIT.
    ENDTRY.
  ENDMETHOD.
ENDCLASS.

FORM f.
  DO 3 TIMES.
    EXIT.
  ENDDO.
  RETURN.
ENDFORM.

FORM g.
  EXIT from step-loop.
  EXIT from sql.
  EXIT ##NEEDED.
ENDFORM.

START-OF-SELECTION.
  EXIT.
