#--- {"source": "case a\nin 1\nin 2 then\nin 3\n  # b\nin 4 then 5\nin 6 # c\nend\n"}
#--- {"source": "case a\nin 1 # rubocop:disable Lint/EmptyInPattern\nin 2\n  nil\nin 3\nelse\n  # d\nend\n"}
#--- {"source": "case a\nin 1\n  # b\nend\n", "config": {"AllowComments": false}}
