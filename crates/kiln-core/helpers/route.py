import http.client,json,os,sys
c=http.client.HTTPConnection("127.0.0.1",4000,timeout=4)
c.request("GET","/v1/models",headers={"Authorization":"Bearer "+os.environ["LITELLM_MASTER_KEY"]})
sys.exit(0 if any(x["id"]==sys.argv[1] for x in json.load(c.getresponse())["data"]) else 1)
