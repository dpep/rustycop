#--- {"source": "case a\nin b: 1, c: 2 then 1\nin c: 2, b: 1 then 2\nin 1 | 2 then 3\nin 2 | 1 then 4\nin 1 if d then 5\nin 1 if d then 6\nin 1 unless d then 7\nin 1 then 8\nin 1 then 9\nin [1, 2] then 10\nin 1|2 if d then 11\nin 2|1 if d then 12\nelse 13\nend\n"}
#--- {"source": "case a\nin [\"x\", \"y\"] then 1\nin Foo | Bar then 2\nend\n"}
#--- {"source": "case a\nin 1|2|3\nin 3|1|2\nin A(b:, c:)\nin A(c:, b:)\nin {b:}\nin b:\nend\n"}
