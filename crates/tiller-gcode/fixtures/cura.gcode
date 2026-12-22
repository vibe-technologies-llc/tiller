;FLAVOR:Marlin
;TIME:3661
;Filament used: 1.52034m, 0.25m
;Layer height: 0.2
;MINX:90
;MINY:90
;MINZ:0.2
;MAXX:130
;MAXY:130
;MAXZ:18.6
;TARGET_MACHINE.NAME:Creality Ender-3 S1
;Generated with Cura_SteamEngine 5.6.0
;
; thumbnail begin 32x32 156
; iVBORw0KGgoAAAANSUhEUgAAACAAAAAgCAIAAAD8GO2jAAAAO0lEQVR4nO3RQREAMAjEwKMC66bGUV
; AJ4cMvK+CYCdXvZtNZXY8HBvwBMhEyETIRMhEyETIRMhEyUcgHQUQB9Tt9ohwAAAAASUVORK5CYII=
; thumbnail end
;
M140 S60
M105
M190 S60
M104 S205
M109 S205
M82 ;absolute extrusion mode
;Nozzle diameter = 0.4
;Filament type = PLA
;Filament name = Generic PLA
;Filament weight = [4.53, 0.75]
G28 ;Home
G92 E0
G1 X0.1 Y20 Z0.3 F5000.0 ;Move to start position
G1 X0.1 Y200.0 Z0.3 F1500.0 E15 ;Draw the first line
G1 X0.4 Y20 Z0.3 F1500.0 E30 ;Draw the second line
G92 E0
G1 Z2.0 F3000
;LAYER_COUNT:93
;LAYER:0
M107
G0 F6000 X90 Y90 Z0.2
;TYPE:SKIRT
G1 F1200 X130 Y90 E1.3
G1 X130 Y130 E2.6
G0 F6000 X100.2 Y101.1
;MESH:clip.stl
;TYPE:WALL-OUTER
G1 F1200 X120.2 Y101.1 E3.2
G1 X120.2 Y118.9 E3.8
G1 X100.2 Y118.9 E4.4
G1 X100.2 Y101.1 E5
;MESH:NONMESH
G0 F600 X100 Y101 Z0.4
;TIME_ELAPSED:40.119
;LAYER:1
;TYPE:WALL-OUTER
;MESH:clip.stl
G1 F1200 X20 Y20 E6
;TIME_ELAPSED:3661.250
M140 S0
G91 ;Relative positioning
G1 E-2 F2700 ;Retract a bit
G1 Z10 ;Raise Z more
G90 ;Absolute positioning
M104 S0
;End of Gcode
;SETTING_3 {"global_quality": "[general]\\nversion = 4\\nname = Standard #2\\n\\n[values]\\nadhesion_type = skirt\\nprint_sequ
;SETTING_3 ence = all_at_once\\n"}
