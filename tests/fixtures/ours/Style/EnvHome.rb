#--- {"source": "ENV['HOME']\n::ENV.fetch('HOME')\nENV.fetch 'HOME', nil\nENV.fetch('HOME', nil, 1)\nENV.[]('HOME')\n"}
#--- {"source": "ENV.fetch('HOME') { 1 }\nENV.fetch('HOME', &a)\nENV.fetch('HOME', nil) { _1 }\nENV&.fetch('HOME')\nA::ENV['HOME']\nENV['HOME'] = 1\nENV['HOME'] ||= 1\nENV[:HOME]\nENV[\"HOME\"] += 'a'\nENV[\"#{a}HOME\"]\na(ENV, 'HOME')\nENV.key?('HOME')\n"}
