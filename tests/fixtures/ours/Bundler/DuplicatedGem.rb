#--- {"source": "gem 'a'\ngem 'a'\ngem 'a', '1',\n    '2'\ngem \"b\"\ngem 'é'; gem 'é'\ngem 'b', c: 1\n"}
#--- {"source": "if a\n  gem 'a'\nelsif b\n  gem 'c'\n  gem 'a'\nelse\n  gem 'a'\nend\ncase a\nwhen b\n  gem 'd'\nelse\n  c { gem 'd' }\nend\nif a then gem 'f' else gem 'f' end\ngem 'e' if a\ngem 'e' unless a\n"}
#--- {"source": "    gem 'a',\n'b'\n    gem 'a',\n'b'\n"}
#--- {"source": "gem 'a' if b\ngem 'a'\ncase c\nwhen d then gem 'e'\nwhen f then gem 'e'\nend\n"}
