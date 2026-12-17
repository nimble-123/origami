FUNCTION z_demo_check
  IMPORTING
    iv_number TYPE i
    VALUE(iv_date) TYPE d DEFAULT sy-datum
  EXPORTING
    ev_partner TYPE string
  TABLES
    et_items STRUCTURE zitem OPTIONAL
  EXCEPTIONS
    not_found.

  IF iv_number IS INITIAL.
    RAISE not_found.
  ENDIF.
ENDFUNCTION.
FUNCTION z_a IMPORTING iv TYPE i.
ENDFUNCTION.
FUNCTION z_b.
ENDFUNCTION.
FUNCTION z_c importing iv_a type i exporting ev_b type string changing cv_c type i raising zcx_error.
ENDFUNCTION.
