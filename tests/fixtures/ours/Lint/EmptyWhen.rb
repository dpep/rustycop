#--- {"source": "case a\nwhen b\nwhen c then\nwhen d # e\nwhen f\n  # g\nwhen h then ()\nelse\nend\n"}
#--- {"source": "case\nwhen a then # rubocop:disable Lint/EmptyWhen\nwhen b # rubocop:disable Lint/EmptyWhen\nwhen c\n  # d\nend\n"}
#--- {"source": "case a\nwhen b # c\n  # d\nwhen e then f\nend\n", "config": {"AllowComments": false}}
