// Heartcore LSL Bridge v2.0, after the Aurora LSL Bridge v1.45: it holds
// Movelock and nothing else moves the avatar. Movelock physics follow
// Firestorm's movelockMe (EBEDD1D2-A320-43f5-88CF-DD47BBCA5DFB.lsltxt,
// originally LGPL 2.1). The read-only queries run in query.lsl, so a busy
// region cannot halt Movelock with a Stack-Heap Collision.
string FOLDER = "__FOLDER__";
string VERSION = "2.0";
string gURL;
key gToken;
key gURLRequest;
key gOwner;
integer gSequence;
integer gEnabled;
integer gMoving;
integer gSeated;
integer gLocked;
integer gRetryURL;
float gRetryAt;
float gNextHello;
// Derived from this root's key at each rez, as the viewer does
// (world/bridge.rs private_channel): no fixed channel to listen to.
integer DISCOVERY_CHANNEL;
integer gDiscoveryListener;
integer gHelloPending;
integer CONTROLS;
vector gAnchor;
integer gReportedLock;
// A held Movelock needs no timer, as Firestorm's movelockMe: its sled target
// persists until it is stopped. One short settle window reports the confirmed
// hold to the viewer (see syncTimer and setLock); never left running.
float gSettleUntil;
integer gSettleTries;
integer gInitialized;
integer gPermissionsReady;
integer gPaired;
float gDiscoveryDeadline;

bootStatus() {
    // No endpoint or authentication key in diagnostic status messages.
    if (gPaired) llOwnerSay("<heartcoreBridgeStatus>" + VERSION + "|" + FOLDER + "|" + (string)gPermissionsReady
        + "|" + (string)(gURL != "") + "</heartcoreBridgeStatus>");
}

announce() {
    if (gPaired && gHelloPending && gURL != "" && gPermissionsReady && (llGetPermissions() & PERMISSION_TAKE_CONTROLS)
        && llGetPermissionsKey() == gOwner) {
        gHelloPending = FALSE;
        llOwnerSay("<heartcoreBridge>" + VERSION + "|" + FOLDER + "|" + gURL + "|" + (string)gToken + "</heartcoreBridge>");
    }
}
discover(integer channel, key sender, string message) {
    // A negative channel is not authentication. Only the wearer's own chat,
    // addressed to this root, may request an announcement. Physics commands
    // still require the current random token and an increasing HTTP sequence.
    if (!gInitialized || !llGetAttached() || channel != DISCOVERY_CHANNEL || sender != gOwner
        || message != "heartcoreHello|" + (string)llGetKey() || llGetTime() < gNextHello) return;
    gNextHello = llGetTime() + 5.0;
    gHelloPending = TRUE;
    gPaired = TRUE;
    gDiscoveryDeadline = 0.0;
    takeControls();
    announce();
    if (gHelloPending) bootStatus();
    syncTimer();
}

syncTimer() {
    // A lock that only holds keeps no timer: the sled target set by setLock
    // persists and control events report a release. A settle tick below
    // reports the confirmed hold once and stops. A timer here would cost
    // every region resident script time: Third-Party Viewer policy 2.f, as
    // Firestorm's timer-free movelockMe.
    if (gSettleUntil > 0.0) llSetTimerEvent(0.3);
    else if (gDiscoveryDeadline > 0.0) llSetTimerEvent(1.0);
    else if (gRetryURL) llSetTimerEvent(5.0);
    else llSetTimerEvent(0.0);
}
takeControls() {
    if (!gPermissionsReady && llGetAttached() && (llGetPermissions() & PERMISSION_TAKE_CONTROLS)
        && llGetPermissionsKey() == gOwner) {
        // Movelock only observes them, as Firestorm: the avatar keeps moving
        // by its own controls.
        llTakeControls(CONTROLS, TRUE, TRUE);
        gPermissionsReady = TRUE;
    }
}
string status() {
    integer held = gLocked && llVecDist(llGetPos(), gAnchor) < 0.35 && llVecMag(llGetVel()) < 0.5;
    gReportedLock = held;
    return (string)gSequence + "|" + (string)gEnabled + "|" + (string)held + "|" + (string)gMoving + "|" + (string)gSeated
        // Mono's lowest free memory since start: the viewer logs the margin.
        + "|" + (string)llGetFreeMemory();
}
report() { if (gPaired && llGetAttached()) llOwnerSay("<heartcoreMoveLock>" + status() + "</heartcoreMoveLock>"); }
setLock(integer yes) {
    if (yes == gLocked) return;
    gLocked = yes;
    if (yes) {
        // 10 cm below, as movelockMe: the floor stops the avatar, so the
        // motor presses it down instead of balancing it against gravity,
        // which bobbed it up and down by a few centimetres (#1248).
        gAnchor = llGetPos() - <0, 0, 0.1>;
        llSetVehicleType(VEHICLE_TYPE_SLED);
        llSetVehicleFloatParam(VEHICLE_LINEAR_FRICTION_TIMESCALE, 0.05);
        llSetVehicleFloatParam(VEHICLE_ANGULAR_FRICTION_TIMESCALE, 0.05);
        llMoveToTarget(gAnchor, 0.05);
        // As movelockMe: the target is set at acquisition and re-asserted
        // only inside the bounded settle window, which reports the confirmed
        // hold and then stops the timer.
        gSettleUntil = llGetTime() + 0.6;
        gSettleTries = 2;
    } else {
        gSettleUntil = 0.0;
        llStopMoveToTarget();
        llSetVehicleType(VEHICLE_TYPE_NONE);
    }
    syncTimer();
}
syncLock() {
    // No timer polls the seat state any more: the viewer sends a command on a
    // sit or stand, and this simulator read is the authoritative check.
    gSeated = (llGetAgentInfo(gOwner) & AGENT_SITTING) != 0;
    // Only simulator control events detect voluntary movement. Velocity,
    // bumps, buoyancy and viewer HTTP motion hints cannot release the anchor.
    setLock(gEnabled && !gSeated && !gMoving);
    if (gLocked) llMoveToTarget(gAnchor, 0.05);
}
requestURL() {
    // Only a viewer confirmed during this login may receive URL renewals.
    // on_rez/initialize revoke saved pairing before another viewer can see it.
    if (gPaired) gHelloPending = TRUE;
    llReleaseURL(gURL);
    gURL = "";
    gToken = llGenerateKey();
    gSequence = 0;
    gRetryURL = FALSE;
    gURLRequest = llRequestSecureURL();
    syncTimer();
}
detachUnsupported() {
    // Unlike the Legacy script's first owner-chat handshake, discovery is
    // entirely viewer-initiated. Give cold login/inventory loading 60 seconds.
    // PERMISSION_ATTACH is automatically granted on the wearer's attachment;
    // check it before detaching to avoid a script error on the debug channel.
    if (!gInitialized || !llGetAttached() || gPaired || gDiscoveryDeadline <= 0.0
        || llGetTime() < gDiscoveryDeadline) return;
    gDiscoveryDeadline = llGetTime() + 5.0;
    if (llGetPermissionsKey() == gOwner && (llGetPermissions() & PERMISSION_ATTACH)) llDetachFromAvatar();
    else llRequestPermissions(gOwner, PERMISSION_TAKE_CONTROLS | PERMISSION_ATTACH);
}
initialize() {
    // state_entry and attach can both arrive for the same rez. A second
    // llRequestPermissions clears the first grant while its event is queued.
    if (gInitialized) return;
    gInitialized = TRUE;
    gPermissionsReady = FALSE;
    gHelloPending = FALSE;
    gPaired = FALSE;
    gDiscoveryDeadline = llGetTime() + 60.0;
    gNextHello = 0.0;
    CONTROLS =CONTROL_FWD | CONTROL_BACK | CONTROL_LEFT | CONTROL_RIGHT | CONTROL_UP | CONTROL_DOWN;
    gOwner = llGetOwner();
    llListenRemove(gDiscoveryListener);
    DISCOVERY_CHANNEL = -0x10000000 - (integer)("0x" + llGetSubString((string)llGetKey(), 0, 6));
    gDiscoveryListener = llListen(DISCOVERY_CHANNEL, "", gOwner, "heartcoreHello|" + (string)llGetKey());
    gEnabled = FALSE;
    gMoving = FALSE;
    gReportedLock = FALSE;
    gSettleUntil = 0.0;
    gSettleTries = 0;
    // A reset must remove any physics left by the previous script instance.
    llStopMoveToTarget();
    llSetVehicleType(VEHICLE_TYPE_NONE);
    gLocked = FALSE;
    // The library rock is only a copyable container. Normalize it on every
    // attachment, including upgrades of an existing bridge.
    llSetLinkPrimitiveParamsFast(LINK_THIS, [
        PRIM_TYPE, PRIM_TYPE_BOX, PRIM_HOLE_DEFAULT, <0,1,0>, 0.0, ZERO_VECTOR, <1,1,0>, ZERO_VECTOR,
        PRIM_SIZE, <0.01,0.01,0.01>,
        PRIM_TEXTURE, ALL_SIDES, TEXTURE_PLYWOOD, <1,1,0>, ZERO_VECTOR, 0.0,
        PRIM_COLOR, ALL_SIDES, <1,1,1>, 0.0,
        PRIM_DESC, ""
    ]);
    // Request all together: a later request would replace the controls grant.
    llRequestPermissions(gOwner, PERMISSION_TAKE_CONTROLS | PERMISSION_ATTACH);
    requestURL();
}
default {
    state_entry() { if (llGetAttached()) initialize(); }
    attach(key wearer) {
        if (wearer) initialize();
        else {
            gPaired = FALSE;
            gDiscoveryDeadline = 0.0;
            gInitialized = FALSE;
            gPermissionsReady = FALSE;
            gEnabled = FALSE;
            gRetryURL = FALSE;
            gHelloPending = FALSE;
            llListenRemove(gDiscoveryListener);
            gDiscoveryListener = 0;
            llSetTimerEvent(0);
            setLock(FALSE);
            llReleaseControls();
            llReleaseURL(gURL);
            gURL = "";
            gURLRequest = NULL_KEY;
            gToken = NULL_KEY;
        }
    }
    on_rez(integer start) {
        // on_rez precedes attach. llResetScript here erases that queued
        // attach event before the simulator has finished attaching the prim.
        // Preserve the queue; attach starts a fresh URL/permission generation.
        gPaired = FALSE;
        gEnabled = FALSE;
        gDiscoveryDeadline = 0.0;
        gInitialized = FALSE;
        gPermissionsReady = FALSE;
        gHelloPending = FALSE;
        llListenRemove(gDiscoveryListener);
        gDiscoveryListener = 0;
        llSetTimerEvent(0.0);
    }
    run_time_permissions(integer granted) {
        if (llGetAttached() && (granted & PERMISSION_TAKE_CONTROLS)
            && (llGetPermissions() & PERMISSION_TAKE_CONTROLS) && llGetPermissionsKey() == gOwner) {
            takeControls();
            announce();
        }
        detachUnsupported();
    }
    listen(integer channel, string name, key sender, string message) {
        discover(channel, sender, message);
    }
    control(key owner, integer level, integer edge) {
        integer moving = (level & CONTROLS) != 0;
        if (moving != gMoving) {
            gMoving = moving;
            if (gEnabled) { syncLock(); report(); }
        }
    }
    changed(integer change) {
        if (change & CHANGED_OWNER) llResetScript();
        else if (gInitialized && llGetAttached() && (change & (CHANGED_REGION | CHANGED_REGION_START | CHANGED_TELEPORT))) {
            // Pairing belongs to this login, not an endpoint. Duplicate region
            // events must still renew a confirmed Heartcore session without a new
            // probe. Unpaired crossings retain the original detach deadline.
            setLock(FALSE);
            llSetTimerEvent(0);
            // The viewer probes as soon as it sees the worn root in the new
            // region; a probe answered just before the move must not delay it.
            gNextHello = 0.0;
            requestURL();
            syncLock();
        }
    }
    timer() {
        detachUnsupported();
        if (gRetryURL && llGetTime() >= gRetryAt) requestURL();
        if (gEnabled) {
            integer seated = gSeated;
            integer locked = gLocked;
            syncLock();
            integer held = gLocked && llVecDist(llGetPos(), gAnchor) < 0.35 && llVecMag(llGetVel()) < 0.5;
            if (seated != gSeated || locked != gLocked || held != gReportedLock) report();
        }
        if (gSettleUntil > 0.0 && llGetTime() >= gSettleUntil) {
            // Bounded: an avatar that cannot reach its anchor (a wall, a lift)
            // must not keep a timer alive for ever.
            if (gLocked && !gReportedLock && gSettleTries > 1) {
                --gSettleTries;
                gSettleUntil = llGetTime() + 0.6;
            } else gSettleUntil = 0.0;
        }
        syncTimer();
    }
    http_request(key request, string method, string body) {
        if (method == URL_REQUEST_GRANTED) {
            if (request != gURLRequest) { llReleaseURL(body); return; }
            gURL = body;
            syncTimer();
            announce();
        } else if (method == URL_REQUEST_DENIED) {
            if (request != gURLRequest) return;
            gRetryURL = TRUE;
            gRetryAt = llGetTime() + 5.0;
            syncTimer();
            if (gPaired && gHelloPending) {
                gHelloPending = FALSE;
                llOwnerSay("<heartcoreBridgeError>url</heartcoreBridgeError>");
            }
        } else if (method == "POST") {
            if (!gPaired) { llHTTPResponse(request, 403, "unpaired"); return; }
            // llGetHTTPHeader cannot read custom headers: authenticate the
            // bounded POST body instead (wiki.secondlife.com/wiki/LlGetHTTPHeader).
            // Read-only queries live in the separate query.lsl script.
            list parts = llParseStringKeepNulls(body, ["|"], []);
            if (llStringLength(body) > 256 || llGetListLength(parts) != 4 || llList2String(parts, 1) != (string)gToken) {
                llHTTPResponse(request, 403, "denied"); return;
            }
            if ((llGetPermissions() & PERMISSION_TAKE_CONTROLS) == 0) {
                llHTTPResponse(request, 409, "permissions"); return;
            }
            integer sequence = (integer)llList2String(parts, 2);
            if (llList2String(parts, 0) != "lock" || sequence <= 0) {
                llHTTPResponse(request, 400, "invalid"); return;
            }
            if (sequence > gSequence) {
                gSequence = sequence;
                gEnabled = llList2Integer(parts, 3) != 0;
                syncLock();
            }
            llHTTPResponse(request, 200, status());
            syncTimer();
        } else if (method == "GET" || method == "PUT" || method == "DELETE") llHTTPResponse(request, 405, "method");
    }
}
