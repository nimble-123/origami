CLASS zcl_demo DEFINITION PUBLIC FINAL CREATE PUBLIC.
  PUBLIC SECTION.
    METHODS read_all
      RETURNING VALUE(rt_all) TYPE ty_all.

    METHODS read_one IMPORTING iv_id TYPE i.

    METHODS read_two IMPORTING iv_id TYPE i
                               iv_x  TYPE i.
ENDCLASS.


CLASS zcl_demo IMPLEMENTATION.
  METHOD check.
    MODIFY ENTITIES OF zi_demo IN LOCAL MODE ENTITY demo UPDATE FIELDS ( status ) WITH VALUE #( ( %tky = key-%tky ) ) REPORTED DATA(r).
    MODIFY ENTITIES OF zi_demo IN LOCAL MODE
           ENTITY demo UPDATE FIELDS ( status ) WITH upd
           REPORTED DATA(r).
    READ ENTITIES OF zi_demo IN LOCAL MODE ENTITY demo ALL FIELDS WITH CORRESPONDING #( keys ) RESULT DATA(lt_result) FAILED DATA(lt_failed).
    LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>)
         WHERE status = 'A' AND category = 'B'.
    ENDLOOP.
    LOOP AT lt_items ASSIGNING FIELD-SYMBOL(<ls_item>) WHERE status = 'A' AND category = 'B' AND amount > 100 AND currency = 'EUR' AND x = 1 AND y = 2.
    ENDLOOP.
    LOOP AT lt_items INTO DATA(ls_item) WHERE status = 'A'.
    ENDLOOP.
  ENDMETHOD.
ENDCLASS.
