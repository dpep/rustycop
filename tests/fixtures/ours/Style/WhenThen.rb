#--- {"source": "case a\nwhen b; c\nwhen b, *d; e\nwhen f;\nwhen g then h\nwhen i;\n  j\nend\n"}
#--- {"source": "case a when b; c else d end\ncase a when :é ; c end\ncase a when b;() end\n"}
