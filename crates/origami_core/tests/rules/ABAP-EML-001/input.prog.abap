read entities of /DMO/I_Travel_M in local mode entity travel fields ( customer_id ) with corresponding #( keys ) result data(travels) failed data(failed).
modify entities of /dmo/i_travel_m
 entity travel
 create from create_travel
 reported reported
 failed failed
 mapped mapped.
READ ENTITIES OF /dmo/i_travel_m IN LOCAL MODE ENTITY travel BY \_booking ALL FIELDS WITH CORRESPONDING #( keys ) RESULT DATA(bookings).
MODIFY ENTITIES OF /dmo/i_travel_m IN LOCAL MODE ENTITY travel EXECUTE accept FROM CORRESPONDING #( keys ) RESULT DATA(accepted).
modify augmenting entities of /dmo/i_travel_m entity travel update fields ( overall_status ) with augmented_update relating to original_update by relates entity booking create from augmented_create relating to original_create by relates_create.
modify entities in local mode operations operation_table failed data(failed) reported data(reported) mapped data(mapped).
