REPORT zfix_041.

CLASS lcl_names DEFINITION.
  PUBLIC SECTION.
    METHODS normalize
      CHANGING cv_name TYPE csequence.
ENDCLASS.


CLASS lcl_names IMPLEMENTATION.
  METHOD normalize.
    DATA lv_ext  TYPE string.
    DATA lv_name TYPE c LENGTH 30.
    DATA lv_path TYPE string.

    lv_ext = to_upper( lv_ext ).
    lv_ext = to_lower( lv_ext ).
    lv_name = translate( val  = lv_name
                         from = `/-`
                         to   = `__` ).
    lv_path = translate( val  = lv_path
                         from = ` `
                         to   = `X` ).
    cv_name = to_upper( cv_name ).

    " kept: a blank to replace on a text field, a first character twice,
    " no literal as mask, a chain
    TRANSLATE lv_name USING ' X'.
    TRANSLATE lv_path USING 'abac'.
    TRANSLATE lv_path USING cv_name.
    TRANSLATE: lv_ext TO UPPER CASE, lv_path TO LOWER CASE.
  ENDMETHOD.
ENDCLASS.
