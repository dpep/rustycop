#--- {"source": "a.to_s || b\na.to_s or b || c\nto_i || b\na&.to_s || b\na.to_s(1) || b\n"}
#--- {"source": "a || b.to_s || c\na || (b || c.to_s)\n(a || b.to_s) || c\na || b.to_s\n((a || b.to_s)) || c\na && b.to_s || c\n"}
#--- {"source": "a.to_s || b.to_s || c\na.to_s ||\n  b\n"}
