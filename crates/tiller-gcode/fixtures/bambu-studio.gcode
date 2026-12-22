; HEADER_BLOCK_START
; BambuStudio 01.09.05.51
; model printing time: 25m 10s; total estimated time: 31m 20s
; total layer number: 50
; total filament length [mm] : 3207.92,100.08
; total filament volume [cm^3] : 7715.88,240.72
; total filament weight [g] : 9.72,0.28
; filament_density: 1.26,1.26
; filament_diameter: 1.75,1.75
; max_z_height: 10.00
; HEADER_BLOCK_END

; CONFIG_BLOCK_START
; brim_type = auto_brim
; brim_width = 5
; chamber_temperatures = 0
; curr_bed_type = Textured PEI Plate
; filament_colour = #00AE42;#FFFFFF
; filament_settings_id = "Bambu PLA Basic @BBL X1C";"Bambu PLA Matte @BBL X1C"
; filament_type = PLA;PLA
; hot_plate_temp_initial_layer = 55,55
; initial_layer_print_height = 0.2
; layer_height = 0.2
; nozzle_diameter = 0.4
; nozzle_temperature = 220,220
; nozzle_temperature_initial_layer = 225,220
; print_sequence = by layer
; printer_model = Bambu Lab X1 Carbon
; printer_variant = 0.4
; single_extruder_multi_material = 1
; skirt_loops = 1
; textured_plate_temp_initial_layer = 65,65
; CONFIG_BLOCK_END

; EXECUTABLE_BLOCK_START
M73 P0 R31
; FEATURE: Custom
M190 S65 ;set bed temp
M109 S225 ;set nozzle temp
G1 X18.0 Y1.0 Z0.8 F18000 ;Move to start position
M83
G0 X240 E15 F1800
G90
M83 ; only support relative e
; CHANGE_LAYER
; Z_HEIGHT: 0.2
; LAYER_HEIGHT: 0.2
G1 E-.8 F1800
; layer num/total_layer_count: 1/50
G1 X118 Y118 F42000
G1 Z.2
G1 E.8 F1800
; FEATURE: Skirt
; LINE_WIDTH: 0.5
G1 X138 Y118 E.7
; FEATURE: Brim
G1 X120.5 Y120.5 F42000
G1 X135.5 Y120.5 E.5
G1 X135.5 Y135.5 E.5
; FEATURE: Outer wall
G1 X123 Y133 F42000
G3 X133 Y133 I5 J0 E.6
; CHANGE_LAYER
; Z_HEIGHT: 0.4
; LAYER_HEIGHT: 0.2
G1 Z.4
; FEATURE: Outer wall
G1 X10 Y10 E.4
; FEATURE: Custom
M140 S0 ; turn off bed
M104 S0 ; turn off hotend
M73 P100 R0
; EXECUTABLE_BLOCK_END

