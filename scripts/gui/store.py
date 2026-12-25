#!/usr/bin/env python3
"""Downloads a free program's package from the Microsoft Store.

    store.py PRODUCT FILE     store.py 9PFHDD62MXS1 applemusic.msixbundle

PRODUCT is what a page of apps.microsoft.com ends with. The Store's catalogue
says which update a product is, and Microsoft's update service (the protocol
is documented, [MS-WUSP]) where its files are, as for any PC without an
account. Paid and encrypted packages are refused. The file is compared with
the digest that the service gives. That service's certificate comes from
Microsoft's own root (microsoft-root-2011.pem, SHA-1 8F43288A...C0BCFE), which
Linux does not carry.
"""
import base64
import datetime
import hashlib
import html
import json
import re
import ssl
import sys
import urllib.request
from pathlib import Path

CATALOGUE = "https://displaycatalog.mp.microsoft.com/v7.0/products/%s?market=US&languages=en-US&catalogId=1"
SERVICE = "https://fe3.delivery.mp.microsoft.com/ClientWebService/client.asmx"
SPACE = "http://www.microsoft.com/SoftwareDistribution/Server/ClientWebService"
SECURITY = "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-"
# The categories of updates that every PC has.
INSTALLED = [1, 2, 3, 11, 19, 2359974, 2359977, 5169044, 8788830, 23110993, 23110994, 59830006, 59830007, 59830008,
             60484010, 62450018, 62450019, 62450020, 98959022, 98959023, 98959024, 98959025, 98959026, 129905029,
             130040030, 130040031, 130040032, 130040033, 133399034, 138372035, 138372036, 139536037, 158941041,
             158941042, 158941043, 158941044]
DEVICE = html.escape("E:CurrentBranch=ge_release&FlightRing=Retail&InstallLanguage=en-US&OSUILocale=en-US"
                     "&InstallationType=Client&OSSkuId=48&App=WU_STORE&AppVer=10.0.26100.1&OSArchitecture=AMD64"
                     "&IsDeviceRetailDemo=0&IsFlightingEnabled=0&TelemetryLevel=1&DefaultUserRegion=244"
                     "&WuClientVer=10.0.26100.1&OSVersion=10.0.26100.1&DeviceFamily=Windows.Desktop")


def ask(action: str, body: str, path: str = "") -> str:
    now = datetime.datetime.now(datetime.timezone.utc)
    until = now + datetime.timedelta(minutes=5)
    stamp = "%Y-%m-%dT%H:%M:%SZ"
    text = f"""<s:Envelope xmlns:a="http://www.w3.org/2005/08/addressing" xmlns:s="http://www.w3.org/2003/05/soap-envelope">
<s:Header><a:Action s:mustUnderstand="1">{SPACE}/{action}</a:Action><a:To s:mustUnderstand="1">{SERVICE}{path}</a:To>
<o:Security s:mustUnderstand="1" xmlns:o="{SECURITY}secext-1.0.xsd"><Timestamp xmlns="{SECURITY}utility-1.0.xsd">
<Created>{now.strftime(stamp)}</Created><Expires>{until.strftime(stamp)}</Expires></Timestamp>
<w:WindowsUpdateTicketsToken wsu:id="ClientMSA" xmlns:wsu="{SECURITY}utility-1.0.xsd"
 xmlns:w="http://schemas.microsoft.com/msus/2014/10/WindowsUpdateAuthorization"><TicketType Name="AAD" Version="1.0"
 Policy="MBI_SSL"></TicketType></w:WindowsUpdateTicketsToken></o:Security></s:Header>
<s:Body><{action} xmlns="{SPACE}">{body}</{action}></s:Body></s:Envelope>"""
    context = ssl.create_default_context()
    context.load_verify_locations(Path(__file__).with_name("microsoft-root-2011.pem"))
    request = urllib.request.Request(SERVICE + path, text.encode(),
                                     {"Content-Type": "application/soap+xml; charset=utf-8"})
    with urllib.request.urlopen(request, timeout=60, context=context) as answer:
        return answer.read().decode()


def find(pattern: str, text: str) -> str:
    m = re.search(pattern, text, re.S)
    if not m:
        sys.exit(f"store: no {pattern} in the answer")
    return m[1]


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    with urllib.request.urlopen(CATALOGUE % sys.argv[1], timeout=60) as answer:
        sku = json.load(answer)["Product"]["DisplaySkuAvailabilities"][0]["Sku"]["Properties"]
    fits = [p for p in sku["Packages"] if {"x64", "neutral"} & set(p["Architectures"])]
    if not fits:
        sys.exit("store: no package for x64")
    package = min(fits, key=lambda p: p["MaxDownloadSizeInBytes"])
    if package.get("KeyId"):
        sys.exit("store: the package is encrypted")
    name = package["PackageFullName"]
    print(f"{name}, {package['MaxDownloadSizeInBytes'] >> 20} MiB, needs "
          + " ".join(d["PackageIdentity"] for d in package["FrameworkDependencies"]))

    cookie = ask("GetCookie", "<oldCookie/><lastChange>2015-10-21T17:01:07Z</lastChange>"
                 "<currentTime>2015-10-21T17:01:07Z</currentTime><protocolVersion>1.40</protocolVersion>")
    cookie = f"<Expiration>{find('<Expiration>(.*?)<', cookie)}</Expiration>" \
             f"<EncryptedData>{find('<EncryptedData>(.*?)<', cookie)}</EncryptedData>"
    updates = html.unescape(ask("SyncUpdates", f"""<cookie>{cookie}</cookie><parameters><ExpressQuery>false</ExpressQuery>
<InstalledNonLeafUpdateIDs>{"".join(f"<int>{i}</int>" for i in INSTALLED)}</InstalledNonLeafUpdateIDs>
<OtherCachedUpdateIDs/><SkipSoftwareSync>false</SkipSoftwareSync>
<NeedTwoGroupOutOfScopeUpdates>true</NeedTwoGroupOutOfScopeUpdates><FilterAppCategoryIds><CategoryIdentifier>
<Id>{sku["FulfillmentData"]["WuCategoryId"]}</Id></CategoryIdentifier></FilterAppCategoryIds>
<TreatAppCategoryIdsAsInstalled>true</TreatAppCategoryIdsAsInstalled><AlsoPerformRegularSync>false</AlsoPerformRegularSync>
<ComputerSpec/><ExtendedUpdateInfoParameters><XmlUpdateFragmentTypes><XmlUpdateFragmentType>Extended</XmlUpdateFragmentType>
</XmlUpdateFragmentTypes><Locales><string>en-US</string></Locales></ExtendedUpdateInfoParameters>
<ClientPreferredLanguages><string>en-US</string></ClientPreferredLanguages><ProductsParameters>
<SyncCurrentVersionOnly>false</SyncCurrentVersionOnly><DeviceAttributes>{DEVICE}</DeviceAttributes>
<CallerAttributes>E:Interactive=1&amp;IsSeeker=0&amp;</CallerAttributes><Products/></ProductsParameters></parameters>"""))
    # The files of an update and its identity are told apart, under one number.
    for number, files in re.findall(r"<Update><ID>(\d+)</ID><Xml>(.*?)</Xml></Update>", updates, re.S):
        if f'InstallerSpecificIdentifier="{name}"' in files:
            break
    else:
        sys.exit(f"store: the service does not have {name}")
    entry = find(rf'(<File [^>]*InstallerSpecificIdentifier="{re.escape(name)}"[^>]*>)', files)
    digest = find(r' Digest="([^"]+)"', entry)
    info = next(i for i in re.findall(r"<UpdateInfo>.*?</UpdateInfo>", updates, re.S) if f"<ID>{number}</ID>" in i)
    links = ask("GetExtendedUpdateInfo2", f"""<updateIDs><UpdateIdentity>
<UpdateID>{find('UpdateID="([^"]+)"', info)}</UpdateID><RevisionNumber>{find('RevisionNumber="([^"]+)"', info)}</RevisionNumber>
</UpdateIdentity></updateIDs><infoTypes><XmlUpdateFragmentType>FileUrl</XmlUpdateFragmentType></infoTypes>
<deviceAttributes>{DEVICE}</deviceAttributes>""", "/secured")
    where = next((find("<Url>(.*?)</Url>", l) for l in re.findall(r"<FileLocation>.*?</FileLocation>", links, re.S)
                  if digest in l), None)
    if not where:
        sys.exit("store: no address for the package")
    sha = hashlib.sha1()
    with urllib.request.urlopen(html.unescape(where), timeout=60) as answer, open(sys.argv[2], "wb") as out:
        while data := answer.read(1 << 20):
            sha.update(data)
            out.write(data)
    if base64.b64encode(sha.digest()).decode() != digest:
        Path(sys.argv[2]).unlink()
        sys.exit("store: the file is not the one the service told of")
    return 0


if __name__ == "__main__":
    sys.exit(main())
