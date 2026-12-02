REPORT zfix_040.

CLASS lcl_text DEFINITION.
  PUBLIC SECTION.
    DATA mv_text TYPE string.

    METHODS clean
      CHANGING cv_out TYPE string.
ENDCLASS.


CLASS lcl_text IMPLEMENTATION.
  METHOD clean.
    DATA lv_text TYPE string.
    DATA lv_c    TYPE c LENGTH 10.
    DATA lv_n    TYPE n LENGTH 5.
    DATA ls_s    TYPE ty_struc.
    FIELD-SYMBOLS <lv_text> TYPE string.

    DATA(lv_s) = |{ lv_text } { lv_c }|.

    lv_text = condense( lv_text ).
    lv_c = condense( val  = lv_c
                     from = ` `
                     to   = `` ).
    lv_s = condense( lv_s ).
    cv_out = condense( cv_out ).

    " kept: type n, a structure, an attribute, a field symbol, a chain
    CONDENSE lv_n.
    CONDENSE ls_s.
    CONDENSE mv_text.
    CONDENSE <lv_text>.
    CONDENSE: lv_text, lv_c.
  ENDMETHOD.
ENDCLASS.

FORM clean_up CHANGING cv_text TYPE string.
  DATA lv_name TYPE c LENGTH 30.

  cv_text = condense( cv_text ).
  lv_name = condense( lv_name ).
ENDFORM.
