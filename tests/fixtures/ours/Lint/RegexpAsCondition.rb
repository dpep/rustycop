#--- {"source": "if /a/\n  b\nelsif !/a/\nend\na if /b/ && !/c/i\n/a/ ? b : c\nwhile not /a/ do end\nif /#{/a/ ? 1 : 2}/ then b end\n"}
#--- {"source": "!/a/\ncase a\nwhen b then !/c/\nend\nif a then b unless /é/ end\nif a == /b/ then c end\nif (/a/) || b then c end\n"}
