REPORT z.
PARAMETERS: p_all  RADIOBUTTON GROUP g1 DEFAULT 'X' USER-COMMAND ucom,
            p_open RADIOBUTTON GROUP g1,
            p_name TYPE c LENGTH 10 LOWER CASE.
SELECT-OPTIONS: s_a    FOR t001-bukrs,
                s_bbbb FOR t001-land1 NO INTERVALS.
PARAMETERS: p_pack TYPE i DEFAULT 100 OBLIGATORY MATCHCODE OBJECT z_demo_search_help MEMORY ID zmp MODIF ID abc
                   USER-COMMAND change.
PARAMETERS p_single TYPE i DEFAULT 100 OBLIGATORY MATCHCODE OBJECT z_demo_search_help MEMORY ID zmp MODIF ID abc
                    USER-COMMAND change.
PARAMETERS p_x TYPE i.
SELECT-OPTIONS s_date FOR sy-datum DEFAULT '20200101' TO '20201231' OPTION bt SIGN i.
PARAMETERS: p_pack2 TYPE i DEFAULT 100 OBLIGATORY MATCHCODE OBJECT z_demo_search_help MEMORY ID zmp MODIF ID abc
                    USER-COMMAND change,
            p_b     TYPE c AS CHECKBOX.
" kept: a comment inside
PARAMETERS: p_c TYPE i, " the c
            p_d TYPE i.
" a blank in front of the colon
PARAMETERS : p_chk    TYPE c RADIOBUTTON GROUP rg1 MODIF ID rg1,
             p_adjust TYPE c RADIOBUTTON GROUP rg1 MODIF ID rg1.
