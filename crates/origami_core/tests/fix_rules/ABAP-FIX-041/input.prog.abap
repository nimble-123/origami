REPORT zfix_041.

CLASS lcl_names DEFINITION.
  PUBLIC SECTION.
    METHODS normalize CHANGING cv_name TYPE csequence.
ENDCLASS.

CLASS lcl_names IMPLEMENTATION.
  METHOD normalize.
    DATA lv_ext TYPE string.
    DATA lv_name TYPE c LENGTH 30.
    DATA lv_path TYPE string.

    TRANSLATE lv_ext TO UPPER CASE.
    TRANSLATE lv_ext TO LOWER CASE.
    TRANSLATE lv_name USING '/_-_'.
    TRANSLATE lv_path USING ' X'.
    TRANSLATE cv_name TO UPPER CASE.

    " kept: a blank to replace on a text field, a first character twice,
    " no literal as mask, a chain
    TRANSLATE lv_name USING ' X'.
    TRANSLATE lv_path USING 'abac'.
    TRANSLATE lv_path USING cv_name.
    TRANSLATE: lv_ext TO UPPER CASE, lv_path TO LOWER CASE.
  ENDMETHOD.
ENDCLASS.
