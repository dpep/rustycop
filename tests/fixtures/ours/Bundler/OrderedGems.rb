#--- {"source": "gem 'b'\n# é\ngem 'a' # c\n\ngem 'd'\n\ngem 'c'\ngroup :a do\n  gem 'z', '1',\n      '2'\n  gem 'y'\nend\ngem 'B_a'\ngem 'b-A'\ngem 'ba'"}
#--- {"source": "gem 'b', <<~A\n  c\nA\ngem 'a'\ngem \"#{c}\"\ngem 'D'; gem 'C'\ngem 'é'\ngem 'É'\ngem 'd'\n"}
#--- {"source": "gem 'c'\r\n# a\r\ngem 'b'\r\n"}
#--- {"source": "gem 'b'\n# é\ngem 'a'\n", "config": {"TreatCommentsAsGroupSeparators": true}}
#--- {"source": "gem 'b-a'\ngem 'ba'\ngem 'b_a'\n", "config": {"ConsiderPunctuation": true}}
